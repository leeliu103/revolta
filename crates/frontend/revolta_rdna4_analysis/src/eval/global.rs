//! Global memory: the launch's input arrays, which vector loads read, and output arrays, which
//! vector stores write.

use std::collections::BTreeMap;

use revolta_expr::FullOutputs;
use revolta_expr::symbolic_full::{ExprArena, ExprId, StringId};

use super::EvalError;
use super::scalar::KernargBuffer;
use super::wave::{as_f32, concrete_word};
use super::word::Word;

/// How each 32-bit output element is interpreted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputType {
    F32,
    U32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrayKind {
    Input,
    Output(OutputType),
}

/// How an array's bytes hold its elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Element {
    /// A 32-bit word per element, read and written whole; an output's `OutputType` says how a
    /// stored word is interpreted.
    Word,
    /// A bf16 real per two bytes, two to a word, the lower address in the low half. Every
    /// element is a real, so an output's `OutputType` must be `F32`.
    Bf16,
}

impl Element {
    fn bytes(self) -> u64 {
        match self {
            Element::Word => 4,
            Element::Bf16 => 2,
        }
    }
}

/// An array in global memory: element `i` is at `base + i * element bytes`. An input
/// element's value is the symbol for element `i` of `name`; output elements start unwritten,
/// and the kernel cannot load them.
#[derive(Debug, Clone)]
pub struct ArrayDef {
    pub name: String,
    pub base: u64,
    pub len: u64,
    pub kind: ArrayKind,
    pub element: Element,
}

/// An array whose name is interned in the interpreter's arena.
#[derive(Debug)]
struct Region {
    name: StringId,
    base: u64,
    len: u64,
    kind: ArrayKind,
    element: Element,
}

impl Region {
    /// The index of the first element of the word at `address`, if the word lies in the array.
    /// A bf16 word may start at any element: RDNA 4 accesses a word at an unaligned address.
    fn element_at(&self, address: u64) -> Option<u64> {
        let offset = address.checked_sub(self.base)?;
        if !offset.is_multiple_of(self.element.bytes()) {
            return None;
        }
        let index = offset / self.element.bytes();
        let elements_per_word = 4 / self.element.bytes();
        (index + elements_per_word <= self.len).then_some(index)
    }

    /// The index of the element that starts at `address`, if there is one.
    fn index_of_element(&self, address: u64) -> Option<u64> {
        let offset = address.checked_sub(self.base)?;
        let bytes = self.element.bytes();
        let index = offset / bytes;
        (offset.is_multiple_of(bytes) && index < self.len).then_some(index)
    }
}

/// The arrays of a launch, disjoint from each other and from the argument buffer.
#[derive(Debug)]
pub(super) struct GlobalMemory {
    regions: Vec<Region>,
    /// The workgroup's written output elements by address.
    written: BTreeMap<u64, ExprId>,
}

/// Every output array with its written elements, in index order.
pub(crate) type OutputArrays = Vec<(String, Vec<(u64, ExprId)>)>;

impl GlobalMemory {
    /// Validate `arrays` and intern their names in `arena`.
    pub fn new(
        arrays: &[ArrayDef],
        kernarg: &KernargBuffer,
        arena: &mut ExprArena,
    ) -> Result<Self, EvalError> {
        check_unique_names(arrays)?;
        let mut ranges = vec![kernarg_range(kernarg)?];
        for array in arrays {
            if array.element == Element::Bf16 && array.kind == ArrayKind::Output(OutputType::U32) {
                let label = array_label(array);
                return Err(launch_error(format!(
                    "{label} holds bf16 reals, not u32 words"
                )));
            }
            ranges.push(array_range(array)?);
        }
        check_disjoint(&ranges)?;

        let mut regions = Vec::new();
        for array in arrays {
            regions.push(Region {
                name: arena.intern_string(array.name.clone()),
                base: array.base,
                len: array.len,
                kind: array.kind,
                element: array.element,
            });
        }
        Ok(Self {
            regions,
            written: BTreeMap::new(),
        })
    }

    /// The input word at `address`: its element's symbol, or the two symbols of a bf16 array.
    pub fn load_dword(&self, address: u64, arena: &mut ExprArena) -> Result<Word, EvalError> {
        for region in &self.regions {
            let Some(index) = region.element_at(address) else {
                continue;
            };
            if region.kind == ArrayKind::Input {
                return Ok(match region.element {
                    Element::Word => Word::Value(arena.input_element(region.name, index)),
                    Element::Bf16 => Word::Bf16 {
                        low: arena.input_element(region.name, index),
                        high: arena.input_element(region.name, index + 1),
                    },
                });
            }
        }
        Err(EvalError::GlobalRead { address })
    }

    /// The element of a bf16 input at the 2-byte aligned `address`.
    pub fn load_bf16(&self, address: u64, arena: &mut ExprArena) -> Result<ExprId, EvalError> {
        let is_bf16_input =
            |region: &&Region| region.kind == ArrayKind::Input && region.element == Element::Bf16;
        self.regions
            .iter()
            .filter(is_bf16_input)
            .find_map(|region| Some((region.name, region.index_of_element(address)?)))
            .map(|(name, index)| arena.input_element(name, index))
            .ok_or(EvalError::GlobalRead { address })
    }

    /// Record one element of a bf16 output at the 2-byte aligned `address`.
    pub fn store_bf16(&mut self, address: u64, value: ExprId) -> Result<(), EvalError> {
        let is_bf16_output = |region: &&Region| {
            matches!(region.kind, ArrayKind::Output(_)) && region.element == Element::Bf16
        };
        self.regions
            .iter()
            .filter(is_bf16_output)
            .find_map(|region| region.index_of_element(address))
            .ok_or(EvalError::GlobalWrite { address })?;
        self.written.insert(address, value);
        Ok(())
    }

    /// Interpret a stored word according to the output's elements and record their
    /// mathematical values. Output elements cannot be loaded; a later store replaces them.
    pub fn store_dword(
        &mut self,
        address: u64,
        word: Word,
        arena: &mut ExprArena,
    ) -> Result<(), EvalError> {
        let (element, output_type) = self
            .regions
            .iter()
            .find_map(|region| match region.kind {
                ArrayKind::Output(ty) if region.element_at(address).is_some() => {
                    Some((region.element, ty))
                }
                _ => None,
            })
            .ok_or(EvalError::GlobalWrite { address })?;

        // Decode float constants without changing real expressions; integer outputs need known bits.
        let elements = match (element, word) {
            (Element::Bf16, word) => {
                let [low, high] = word
                    .bf16_halves(arena)
                    .ok_or(EvalError::InvalidBf16Output { address })?;
                vec![(address, low), (address + 2, high)]
            }
            (Element::Word, Word::Bf16 { .. }) => {
                return Err(EvalError::InvalidFloatOutput { address });
            }
            (Element::Word, Word::Value(value)) => {
                let value = match output_type {
                    OutputType::F32 => {
                        as_f32(arena, value).ok_or(EvalError::InvalidFloatOutput { address })?
                    }
                    OutputType::U32 => {
                        concrete_word(arena, value)
                            .ok_or(EvalError::InvalidIntegerOutput { address })?;
                        value
                    }
                };
                vec![(address, value)]
            }
        };
        self.written.extend(elements);
        Ok(())
    }

    /// Export the output arrays with only their written elements.
    pub fn into_outputs(self, arena: ExprArena) -> FullOutputs {
        let outputs = self.outputs(&arena);
        FullOutputs { arena, outputs }
    }

    /// Every output array with its written elements, in index order.
    pub fn outputs(&self, arena: &ExprArena) -> OutputArrays {
        self.regions
            .iter()
            .filter(|region| matches!(region.kind, ArrayKind::Output(_)))
            .map(|region| {
                let elements = self
                    .written
                    .iter()
                    .filter_map(|(&address, &value)| {
                        region.index_of_element(address).map(|index| (index, value))
                    })
                    .collect();
                (arena.string(region.name).to_owned(), elements)
            })
            .collect()
    }
}

/// The bytes `start..end` of the argument buffer or of an array, labeled for errors.
struct ByteRange {
    label: String,
    start: u64,
    end: u64,
}

impl ByteRange {
    /// `end` is `None` when the range would end past the address space.
    fn new(label: String, start: u64, end: Option<u64>) -> Result<Self, EvalError> {
        match end {
            Some(end) => Ok(Self { label, start, end }),
            None => Err(launch_error(format!("{label} ends past the address space"))),
        }
    }

    /// An empty range shares no byte with any range.
    fn overlaps(&self, other: &ByteRange) -> bool {
        let shared_start = self.start.max(other.start);
        let shared_end = self.end.min(other.end);
        shared_start < shared_end
    }
}

fn kernarg_range(kernarg: &KernargBuffer) -> Result<ByteRange, EvalError> {
    let end = kernarg.address.checked_add(kernarg.bytes.len() as u64);
    ByteRange::new(
        "the kernel argument buffer".to_owned(),
        kernarg.address,
        end,
    )
}

fn array_range(array: &ArrayDef) -> Result<ByteRange, EvalError> {
    let label = array_label(array);
    if !array.base.is_multiple_of(4) {
        return Err(launch_error(format!("{label} must start 4-byte aligned")));
    }
    let end = match array.len.checked_mul(array.element.bytes()) {
        Some(size) => array.base.checked_add(size),
        None => None,
    };
    ByteRange::new(label, array.base, end)
}

fn check_unique_names(arrays: &[ArrayDef]) -> Result<(), EvalError> {
    for (i, array) in arrays.iter().enumerate() {
        for earlier in &arrays[..i] {
            if earlier.name == array.name {
                let label = array_label(array);
                return Err(launch_error(format!("{label} is declared twice")));
            }
        }
    }
    Ok(())
}

fn check_disjoint(ranges: &[ByteRange]) -> Result<(), EvalError> {
    for (i, first) in ranges.iter().enumerate() {
        for second in &ranges[i + 1..] {
            if first.overlaps(second) {
                let message = format!("{} and {} overlap", first.label, second.label);
                return Err(launch_error(message));
            }
        }
    }
    Ok(())
}

fn array_label(array: &ArrayDef) -> String {
    format!("array {:?}", array.name)
}

fn launch_error(message: String) -> EvalError {
    EvalError::Launch { message }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KERNARG: KernargBuffer = KernargBuffer {
        address: 0x1000,
        bytes: &[0; 16],
    };

    fn array(name: &str, base: u64, kind: ArrayKind) -> ArrayDef {
        ArrayDef {
            name: name.into(),
            base,
            len: 64,
            kind,
            element: Element::Word,
        }
    }

    fn bf16(name: &str, base: u64, kind: ArrayKind) -> ArrayDef {
        ArrayDef {
            element: Element::Bf16,
            ..array(name, base, kind)
        }
    }

    #[test]
    fn loads_the_symbol_of_an_input_element() {
        let mut arena = ExprArena::new();
        let arrays = [
            array("in", 0x2000, ArrayKind::Input),
            array("out", 0x3000, ArrayKind::Output(OutputType::F32)),
        ];
        let global = GlobalMemory::new(&arrays, &KERNARG, &mut arena).unwrap();

        let Ok(Word::Value(element)) = global.load_dword(0x2014, &mut arena) else {
            panic!("a word array's word is one value");
        };
        assert_eq!(arena.display_expr(element), "in[5]");

        // An address inside an element, one past the array, and an output element.
        for address in [0x2002, 0x2100, 0x3000] {
            assert_eq!(
                global.load_dword(address, &mut arena),
                Err(EvalError::GlobalRead { address })
            );
        }
    }

    #[test]
    fn records_the_stores_to_output_elements() {
        let mut arena = ExprArena::new();
        let arrays = [
            array("in", 0x2000, ArrayKind::Input),
            array("out", 0x3000, ArrayKind::Output(OutputType::F32)),
        ];
        let mut global = GlobalMemory::new(&arrays, &KERNARG, &mut arena).unwrap();

        // A symbolic word is a real; a concrete word is the float its bits encode.
        let element = global.load_dword(0x2014, &mut arena).unwrap();
        let one = Word::Value(arena.int(0x3f80_0000));
        global.store_dword(0x3008, element, &mut arena).unwrap();
        global.store_dword(0x3004, one, &mut arena).unwrap();

        let outputs = global.outputs(&arena);
        let [(name, elements)] = outputs.as_slice() else {
            panic!("expected one output array, found {outputs:?}");
        };
        let printed: Vec<_> = elements
            .iter()
            .map(|&(index, value)| (index, arena.display_expr(value)))
            .collect();
        assert_eq!(name, "out");
        assert_eq!(printed, [(1, "1".to_owned()), (2, "in[5]".to_owned())]);
    }

    #[test]
    fn an_integer_output_keeps_the_stored_word() {
        let mut arena = ExprArena::new();
        let arrays = [
            array("in", 0x2000, ArrayKind::Input),
            array("words", 0x3000, ArrayKind::Output(OutputType::U32)),
        ];
        let mut global = GlobalMemory::new(&arrays, &KERNARG, &mut arena).unwrap();
        let one = Word::Value(arena.int(0x3f80_0000));
        let element = global.load_dword(0x2014, &mut arena).unwrap();

        global.store_dword(0x3004, one, &mut arena).unwrap();
        let outputs = global.outputs(&arena);
        assert_eq!(arena.display_expr(outputs[0].1[0].1), "1065353216");

        // A symbolic word has no known bits.
        assert_eq!(
            global.store_dword(0x3008, element, &mut arena),
            Err(EvalError::InvalidIntegerOutput { address: 0x3008 })
        );
    }

    #[test]
    fn rejects_stores_it_cannot_record() {
        let mut arena = ExprArena::new();
        let arrays = [
            array("in", 0x2000, ArrayKind::Input),
            array("out", 0x3000, ArrayKind::Output(OutputType::F32)),
        ];
        let mut global = GlobalMemory::new(&arrays, &KERNARG, &mut arena).unwrap();
        let [one, nan] = [0x3f80_0000, 0x7fc0_0000].map(|bits| Word::Value(arena.int(bits)));

        // An input element, an address inside an element, and one past the array.
        for address in [0x2000, 0x3002, 0x3100] {
            assert_eq!(
                global.store_dword(address, one, &mut arena),
                Err(EvalError::GlobalWrite { address })
            );
        }
        assert_eq!(
            global.store_dword(0x3000, nan, &mut arena),
            Err(EvalError::InvalidFloatOutput { address: 0x3000 })
        );
    }

    #[test]
    fn a_bf16_array_holds_two_elements_to_a_word() {
        let mut arena = ExprArena::new();
        let arrays = [
            bf16("in", 0x2000, ArrayKind::Input),
            bf16("out", 0x3000, ArrayKind::Output(OutputType::F32)),
            array("words", 0x4000, ArrayKind::Input),
            array("reals", 0x5000, ArrayKind::Output(OutputType::F32)),
        ];
        let mut global = GlobalMemory::new(&arrays, &KERNARG, &mut arena).unwrap();

        // A word starts at any element, which is its low half.
        let pair = global.load_dword(0x2004, &mut arena).unwrap();
        let unaligned = global.load_dword(0x2006, &mut arena).unwrap();
        let halves = |word: Word, arena: &mut ExprArena| {
            word.bf16_halves(arena)
                .map(|halves| halves.map(|half| arena.display_expr(half)))
        };
        let named = |low: &str, high: &str| Some([low.to_owned(), high.to_owned()]);
        assert_eq!(halves(pair, &mut arena), named("in[2]", "in[3]"));
        assert_eq!(halves(unaligned, &mut arena), named("in[3]", "in[4]"));
        // A byte inside an element, and the last of the 64 elements, start no word.
        for address in [0x2005, 0x207e] {
            assert_eq!(
                global.load_dword(address, &mut arena),
                Err(EvalError::GlobalRead { address })
            );
        }

        // A stored pair writes two elements; a concrete word's halves are the bf16 values 1
        // and 2 of its bits.
        let constant = Word::Value(arena.int(0x4000_3f80));
        global.store_dword(0x3004, pair, &mut arena).unwrap();
        global.store_dword(0x300a, constant, &mut arena).unwrap();
        let outputs = global.outputs(&arena);
        let elements = outputs[0].1.iter();
        let printed: Vec<_> = elements
            .map(|&(index, value)| (index, arena.display_expr(value)))
            .collect();
        let expected = [(2, "in[2]"), (3, "in[3]"), (5, "1"), (6, "2")];
        assert_eq!(
            printed,
            expected.map(|(index, value)| (index, value.to_owned()))
        );

        // A symbolic value has no known halves, and two halves are no f32.
        let symbol = global.load_dword(0x4000, &mut arena).unwrap();
        assert_eq!(
            global.store_dword(0x3010, symbol, &mut arena),
            Err(EvalError::InvalidBf16Output { address: 0x3010 })
        );
        assert_eq!(
            global.store_dword(0x5000, pair, &mut arena),
            Err(EvalError::InvalidFloatOutput { address: 0x5000 })
        );
    }

    #[test]
    fn loads_one_element_of_a_bf16_input() {
        let mut arena = ExprArena::new();
        let arrays = [
            bf16("in", 0x2000, ArrayKind::Input),
            bf16("out", 0x3000, ArrayKind::Output(OutputType::F32)),
            array("words", 0x4000, ArrayKind::Input),
        ];
        let global = GlobalMemory::new(&arrays, &KERNARG, &mut arena).unwrap();

        // Every element loads alone, the last of the 64 too.
        for (address, element) in [(0x2000, "in[0]"), (0x2006, "in[3]"), (0x207e, "in[63]")] {
            let loaded = global.load_bf16(address, &mut arena).unwrap();
            assert_eq!(arena.display_expr(loaded), element);
        }
        // A byte inside an element, the array's end, an output and a word array hold none.
        for address in [0x2005, 0x2080, 0x3000, 0x4000] {
            assert_eq!(
                global.load_bf16(address, &mut arena),
                Err(EvalError::GlobalRead { address })
            );
        }
    }

    #[test]
    fn stores_one_element_of_a_bf16_output() {
        let mut arena = ExprArena::new();
        let arrays = [
            bf16("in", 0x2000, ArrayKind::Input),
            bf16("out", 0x3000, ArrayKind::Output(OutputType::F32)),
            array("reals", 0x5000, ArrayKind::Output(OutputType::F32)),
        ];
        let mut global = GlobalMemory::new(&arrays, &KERNARG, &mut arena).unwrap();
        let value = global.load_bf16(0x2000, &mut arena).unwrap();

        // Every element is stored alone, the last of the 64 too.
        global.store_bf16(0x3006, value).unwrap();
        global.store_bf16(0x307e, value).unwrap();
        assert_eq!(global.outputs(&arena)[0].1, [(3, value), (63, value)]);
        // A byte inside an element, the array's end, an input and a word array hold none.
        for address in [0x3005, 0x3080, 0x2000, 0x5000] {
            assert_eq!(
                global.store_bf16(address, value),
                Err(EvalError::GlobalWrite { address })
            );
        }
    }

    #[test]
    fn rejects_arrays_it_cannot_place() {
        let input = |name, base| array(name, base, ArrayKind::Input);
        let error = |arrays: &[ArrayDef]| match GlobalMemory::new(
            arrays,
            &KERNARG,
            &mut ExprArena::new(),
        ) {
            Err(EvalError::Launch { message }) => message,
            other => panic!("expected a launch error, found {other:?}"),
        };

        assert_eq!(
            error(&[input("a", 0x2000), input("a", 0x3000)]),
            "array \"a\" is declared twice"
        );
        assert_eq!(
            error(&[input("a", 0x2000), input("b", 0x20fc)]),
            "array \"a\" and array \"b\" overlap"
        );
        assert_eq!(
            error(&[input("a", 0x100c)]),
            "the kernel argument buffer and array \"a\" overlap"
        );
        assert_eq!(
            error(&[input("a", 0x2002)]),
            "array \"a\" must start 4-byte aligned"
        );
        assert_eq!(
            error(&[input("a", u64::MAX - 3)]),
            "array \"a\" ends past the address space"
        );

        // 64 bf16 elements end at 0x2080, and are reals.
        let halves = bf16("a", 0x2000, ArrayKind::Input);
        let behind = [halves.clone(), input("b", 0x2080)];
        assert!(GlobalMemory::new(&behind, &KERNARG, &mut ExprArena::new()).is_ok());
        assert_eq!(
            error(&[halves, input("b", 0x207c)]),
            "array \"a\" and array \"b\" overlap"
        );
        assert_eq!(
            error(&[bf16("a", 0x2000, ArrayKind::Output(OutputType::U32))]),
            "array \"a\" holds bf16 reals, not u32 words"
        );
    }
}
