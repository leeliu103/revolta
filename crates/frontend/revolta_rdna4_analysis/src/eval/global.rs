//! Global memory: the launch's input arrays, which vector loads read, and output arrays, which
//! vector stores write.

use std::collections::BTreeMap;

use revolta_expr::FullOutputs;
use revolta_expr::symbolic_full::{ExprArena, ExprId, StringId};

use super::EvalError;
use super::scalar::KernargBuffer;
use super::wave::{as_f32, concrete_word};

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

/// An array of 32-bit words in global memory: element `i` is at `base + 4 * i`. An input
/// element's value is the symbol for element `i` of `name`; output elements start unwritten,
/// and the kernel cannot load them.
#[derive(Debug, Clone)]
pub struct ArrayDef {
    pub name: String,
    pub base: u64,
    pub len: u64,
    pub kind: ArrayKind,
}

/// An array whose name is interned in the interpreter's arena.
#[derive(Debug)]
struct Region {
    name: StringId,
    base: u64,
    len: u64,
    kind: ArrayKind,
}

impl Region {
    /// The index of the element that starts at `address`, if there is one.
    fn index_of_element(&self, address: u64) -> Option<u64> {
        let offset = address.checked_sub(self.base)?;
        let index = offset / 4;
        (offset.is_multiple_of(4) && index < self.len).then_some(index)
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
            });
        }
        Ok(Self {
            regions,
            written: BTreeMap::new(),
        })
    }

    /// The input word at `address`: its element's symbol.
    pub fn load_dword(&self, address: u64, arena: &mut ExprArena) -> Result<ExprId, EvalError> {
        for region in &self.regions {
            let Some(index) = region.index_of_element(address) else {
                continue;
            };
            if region.kind == ArrayKind::Input {
                return Ok(arena.input_element(region.name, index));
            }
        }
        Err(EvalError::GlobalRead { address })
    }

    /// Interpret a stored word according to the output's elements and record its mathematical
    /// value. Output elements cannot be loaded; a later store replaces them.
    pub fn store_dword(
        &mut self,
        address: u64,
        value: ExprId,
        arena: &mut ExprArena,
    ) -> Result<(), EvalError> {
        let output_type = self
            .regions
            .iter()
            .find_map(|region| match region.kind {
                ArrayKind::Output(ty) if region.index_of_element(address).is_some() => Some(ty),
                _ => None,
            })
            .ok_or(EvalError::GlobalWrite { address })?;

        // Decode float constants without changing real expressions; integer outputs need known bits.
        let value = match output_type {
            OutputType::F32 => {
                as_f32(arena, value).ok_or(EvalError::InvalidFloatOutput { address })?
            }
            OutputType::U32 => {
                concrete_word(arena, value).ok_or(EvalError::InvalidIntegerOutput { address })?;
                value
            }
        };
        self.written.insert(address, value);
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
    let end = match array.len.checked_mul(4) {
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

        let element = global.load_dword(0x2014, &mut arena).unwrap();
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
        let one = arena.int(0x3f80_0000);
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
        let one = arena.int(0x3f80_0000);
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
        let [one, nan] = [0x3f80_0000, 0x7fc0_0000].map(|bits| arena.int(bits));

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
    }
}
