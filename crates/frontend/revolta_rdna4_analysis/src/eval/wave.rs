//! The execution state of one wave of the selected workgroup.

use std::collections::VecDeque;

use id_collections::id_type;
use revolta_expr::arithmetic::encoding::{self, FloatFormat};
use revolta_expr::arithmetic::same_value;
use revolta_expr::symbolic_full::{ExprArena, ExprId, Type, Width};
use revolta_graph::AsyncOpId;

use crate::ir::{GlobalAddress, GlobalBase, InstrId, LaneMask, Sgpr, Vgpr, Vop3Src};

use super::EvalError;
use super::global::GlobalMemory;
use super::word::Word;
use super::word_select::word_select;

/// The lanes of a wave: gfx1201 compute kernels run 32-lane waves (`wavefront_size32`).
pub(crate) const LANES: usize = 32;

/// RDNA 4 has SGPRs s0 to s105; the scalar registers reach to ttmp9 at its operand encoding.
const SGPRS: usize = Sgpr::TTMP9.0 as usize + 1;

/// A wave of the selected workgroup, identified by its index.
/// Wave `w` holds work-items `32w` to `32w + 31`.
#[id_type]
pub struct WaveId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Status {
    Ready,
    /// Blocked at `s_barrier_wait` for barrier phase `phase`, the phase of the wave's own
    /// preceding signal.
    AtBarrier {
        phase: u64,
    },
    /// Executed `s_endpgm`.
    Exited,
}

/// A wave's state; its `WaveId` is its index in the wave table, so the state does not store it.
#[derive(Debug)]
pub(crate) struct WaveState {
    pub pc: InstrId,
    pub registers: WaveRegisters,
    pub status: Status,
    /// EXEC: the wave's active lanes, one bit per lane. Every lane of a wave is active and no
    /// instruction writes it, so vector, memory and LDS instructions run all 32 lanes.
    pub exec: u32,
    /// The destinations of each scalar load `kmcnt` counts that no wait has completed, oldest
    /// first.
    pub km_in_flight: VecDeque<Vec<Sgpr>>,
    /// The destinations of each vector load `loadcnt` counts that no wait has completed, oldest
    /// first.
    pub load_in_flight: VecDeque<Vec<Vgpr>>,
    /// Each DS instruction `dscnt` counts that no wait has completed, oldest first.
    pub ds_in_flight: VecDeque<DsInFlight>,
}

/// A DS instruction in flight: its operation in the event graph and the destinations of a
/// load; a store has none.
#[derive(Debug)]
pub(crate) struct DsInFlight {
    pub op: AsyncOpId,
    pub dst: Vec<Vgpr>,
}

impl WaveState {
    /// A ready wave at the kernel's first instruction, with every lane active.
    pub fn new(registers: WaveRegisters) -> Self {
        Self {
            pc: InstrId(0),
            registers,
            status: Status::Ready,
            exec: u32::MAX,
            km_in_flight: VecDeque::new(),
            load_in_flight: VecDeque::new(),
            ds_in_flight: VecDeque::new(),
        }
    }
}

/// A register's value; a pending value is a load's result, which the wave may neither read nor
/// overwrite before a wait completes the load.
#[derive(Debug, Clone, Copy, PartialEq)]
enum RegValue<T = ExprId> {
    Uninitialized,
    Ready(T),
    Pending(T),
}

/// ScalarValue distinguishes one stored value from 32 separate lane predicates.
/// For a single value, the inner RegValue tracks whether it can be read.
#[derive(Debug, Clone, PartialEq)]
enum ScalarValue {
    /// One value, with RegValue tracking whether it is ready, pending or unwritten.
    /// The wrapper leaves the value unchanged; it may be concrete or symbolic.
    Word(RegValue),
    LaneMask(Box<[ExprId]>),
}

/// A wave's registers: one value per SGPR, and in each lane one per VGPR and the VCC bit.
#[derive(Debug)]
pub(crate) struct WaveRegisters {
    scalar: [ScalarValue; SGPRS],
    scc: Option<bool>, // The scalar condition code, once an instruction writes it.
    vector: Vec<LaneRegisters>,
}

/// One lane's vector registers and its VCC bit as a boolean expression.
#[derive(Debug, Clone)]
struct LaneRegisters {
    values: [RegValue<Word>; 256],
    vcc: Option<ExprId>,
}

impl Default for WaveRegisters {
    fn default() -> Self {
        let lane = LaneRegisters {
            values: [RegValue::Uninitialized; 256],
            vcc: None,
        };
        Self {
            scalar: std::array::from_fn(|_| ScalarValue::Word(RegValue::Uninitialized)),
            scc: None,
            vector: vec![lane; LANES],
        }
    }
}

impl WaveRegisters {
    /// Read an initialized scalar value whose load has completed.
    /// Reject symbolic lane masks, which must be read as individual lane predicates,
    /// because their comparison results are not yet known.
    pub fn read_sgpr(&self, reg: Sgpr) -> Result<ExprId, EvalError> {
        match &self.scalar[usize::from(reg.0)] {
            ScalarValue::Word(RegValue::Ready(value)) => Ok(*value),
            ScalarValue::Word(RegValue::Pending(_)) => Err(EvalError::PendingSgpr(reg)),
            ScalarValue::Word(RegValue::Uninitialized) => Err(EvalError::UninitializedSgpr(reg)),
            ScalarValue::LaneMask(_) => Err(EvalError::SymbolicSgpr(reg)),
        }
    }

    /// A scalar register's concrete 32-bit word.
    pub fn read_sgpr_word(&self, arena: &ExprArena, reg: Sgpr) -> Result<u32, EvalError> {
        let value = self.read_sgpr(reg)?;
        concrete_word(arena, value).ok_or(EvalError::SymbolicSgpr(reg))
    }

    /// The concrete 64-bit word an aligned SGPR pair holds, low word first.
    pub fn read_sgpr_pair(&self, arena: &ExprArena, pair: [Sgpr; 2]) -> Result<u64, EvalError> {
        let low = self.read_sgpr_word(arena, pair[0])?;
        let high = self.read_sgpr_word(arena, pair[1])?;
        Ok(u64::from(low) | (u64::from(high) << 32))
    }

    pub fn write_sgpr_pair(
        &mut self,
        arena: &mut ExprArena,
        pair: [Sgpr; 2],
        value: u64,
    ) -> Result<(), EvalError> {
        // Check both destinations before changing either register.
        for reg in pair {
            self.check_scalar_destination(reg)?;
        }
        let low = arena.int(i64::from(value as u32));
        let high = arena.int(i64::from((value >> 32) as u32));
        self.write_sgpr(pair[0], low)?;
        self.write_sgpr(pair[1], high)
    }

    /// Write a scalar register unless a load is still writing to it.
    pub fn write_sgpr(&mut self, reg: Sgpr, value: ExprId) -> Result<(), EvalError> {
        self.check_scalar_destination(reg)?;
        // Writing a value replaces any comparison predicates previously held here.
        self.scalar[usize::from(reg.0)] = ScalarValue::Word(RegValue::Ready(value));
        Ok(())
    }

    /// Allow a write to replace a value or mask, but not an unfinished load.
    fn check_scalar_destination(&self, reg: Sgpr) -> Result<(), EvalError> {
        match self.scalar[usize::from(reg.0)] {
            ScalarValue::Word(RegValue::Pending(_)) => Err(EvalError::PendingSgpr(reg)),
            _ => Ok(()),
        }
    }

    /// Keep loaded values unreadable until a wait establishes their completion.
    pub(super) fn start_scalar_load<const N: usize>(
        &mut self,
        dst: [Sgpr; N],
        values: [ExprId; N],
    ) -> Result<(), EvalError> {
        // Check every destination before changing any register.
        for reg in dst {
            self.check_scalar_destination(reg)?;
        }

        for (reg, value) in dst.into_iter().zip(values) {
            self.scalar[usize::from(reg.0)] = ScalarValue::Word(RegValue::Pending(value));
        }
        Ok(())
    }

    /// A completed scalar load makes `dst` readable; the stored expression stays the same.
    pub(super) fn finish_scalar_load(&mut self, dst: &[Sgpr]) {
        for reg in dst {
            let value = &mut self.scalar[usize::from(reg.0)];
            if let ScalarValue::Word(RegValue::Pending(loaded)) = *value {
                *value = ScalarValue::Word(RegValue::Ready(loaded));
            }
        }
    }

    /// Read the 64-bit address an SGPR pair holds as two concrete words, low word first.
    pub fn read_concrete_address(
        &self,
        arena: &ExprArena,
        base: [Sgpr; 2],
    ) -> Result<u64, EvalError> {
        let mut words = [0u32; 2];
        for (word, reg) in words.iter_mut().zip(base) {
            let value = self.read_sgpr(reg)?;
            *word = arena
                .as_int_const(value)
                .and_then(|value| u32::try_from(value).ok())
                .ok_or(EvalError::InvalidAddressRegister(reg))?;
        }
        Ok(u64::from(words[0]) | (u64::from(words[1]) << 32))
    }

    pub fn read_scc(&self) -> Result<bool, EvalError> {
        self.scc.ok_or(EvalError::UninitializedScc)
    }

    pub fn write_scc(&mut self, scc: bool) {
        self.scc = Some(scc);
    }

    /// Read a lane's vector register, rejecting an unwritten register or a pending load's
    /// destination.
    pub fn read_vgpr(&self, lane: usize, reg: Vgpr) -> Result<ExprId, EvalError> {
        match self.read_vgpr_word(lane, reg)? {
            Word::Value(value) => Ok(value),
            Word::Bf16 { .. } => Err(EvalError::Bf16Halves { lane, reg }),
        }
    }

    /// Read a lane's vector register as a word in either form, as stores and lane exchanges do.
    pub(super) fn read_vgpr_word(&self, lane: usize, reg: Vgpr) -> Result<Word, EvalError> {
        match self.vector[lane].values[usize::from(reg.0)] {
            RegValue::Ready(word) => Ok(word),
            RegValue::Pending(_) => Err(EvalError::PendingVgpr { lane, reg }),
            RegValue::Uninitialized => Err(EvalError::UninitializedVgpr { lane, reg }),
        }
    }

    /// `lane`'s `reg` as an f32 operand: a concrete word is the float its bits encode, and a
    /// symbolic value is a real, as floats are exact reals in Revolta.
    pub fn read_f32(
        &self,
        arena: &mut ExprArena,
        lane: usize,
        reg: Vgpr,
    ) -> Result<ExprId, EvalError> {
        let value = self.read_vgpr(lane, reg)?;
        as_f32(arena, value).ok_or(EvalError::InvalidFloatVgpr { lane, reg })
    }

    /// `lane`'s value of a VOP3 f32 source; a constant is the float its bits encode.
    pub fn read_f32_src(
        &self,
        arena: &mut ExprArena,
        lane: usize,
        src: Vop3Src,
    ) -> Result<ExprId, EvalError> {
        match src {
            Vop3Src::Vgpr(reg) => self.read_f32(arena, lane, reg),
            Vop3Src::Sgpr(reg) => {
                let value = self.read_sgpr(reg)?;
                as_f32(arena, value).ok_or(EvalError::InvalidFloatSgpr(reg))
            }
            Vop3Src::Inline(bits) => {
                f32_from_bits(arena, bits).ok_or(EvalError::InvalidFloatConstant(bits))
            }
        }
    }

    /// `lane`'s value of a VOP3 source, as its 32 bits.
    pub fn read_src(
        &self,
        arena: &mut ExprArena,
        lane: usize,
        src: Vop3Src,
    ) -> Result<ExprId, EvalError> {
        match src {
            Vop3Src::Vgpr(reg) => self.read_vgpr(lane, reg),
            Vop3Src::Sgpr(reg) => self.read_sgpr(reg),
            Vop3Src::Inline(bits) => Ok(arena.int(i64::from(bits))),
        }
    }

    /// The address `lane` accesses in a global instruction: an SGPR-pair base plus a 32-bit
    /// VGPR offset, which gfx1201 zero-extends, or for `off` the 64-bit address in a VGPR pair,
    /// plus the instruction's immediate offset.
    pub fn global_address(
        &self,
        arena: &ExprArena,
        lane: usize,
        address: GlobalAddress,
    ) -> Result<u64, EvalError> {
        let base = match address.base {
            GlobalBase::Scalar { vaddr, saddr } => {
                let base = self.read_concrete_address(arena, saddr)?;
                let offset = self.read_concrete_address_vgpr(arena, lane, vaddr)?;
                base.checked_add(u64::from(offset))
            }
            GlobalBase::Vector([low, high]) => {
                let low = self.read_concrete_address_vgpr(arena, lane, low)?;
                let high = self.read_concrete_address_vgpr(arena, lane, high)?;
                Some(u64::from(low) | u64::from(high) << 32)
            }
        };
        base.and_then(|sum| sum.checked_add_signed(i64::from(address.offset)))
            .ok_or(EvalError::AddressOverflow)
    }

    /// `lane`'s concrete 32-bit word in an address VGPR.
    pub fn read_concrete_address_vgpr(
        &self,
        arena: &ExprArena,
        lane: usize,
        reg: Vgpr,
    ) -> Result<u32, EvalError> {
        let value = self.read_vgpr(lane, reg)?;
        concrete_word(arena, value).ok_or(EvalError::InvalidAddressVgpr { lane, reg })
    }

    /// `lane`'s VCC bit, which must have been written by a comparison.
    pub fn read_vcc(&self, lane: usize) -> Result<ExprId, EvalError> {
        self.vector[lane]
            .vcc
            .ok_or(EvalError::UninitializedVcc { lane })
    }

    /// VCC as a 32-bit lane mask; every lane's bit must be a concrete boolean.
    pub fn read_vcc_mask(&self, arena: &ExprArena) -> Result<u32, EvalError> {
        let mut mask = 0;
        for lane in 0..self.vector.len() {
            let bit = self.read_vcc(lane)?;
            match arena.as_bool(bit) {
                Some(true) => mask |= 1 << lane,
                Some(false) => {}
                None => return Err(EvalError::SymbolicVcc { lane }),
            }
        }
        Ok(mask)
    }

    /// Write a 32-bit lane mask to VCC, bit `i` for lane `i`.
    pub fn write_vcc_mask(&mut self, arena: &mut ExprArena, mask: u32) {
        for lane in 0..self.vector.len() {
            let bit = arena.bool_val((mask >> lane) & 1 == 1);
            self.write_vcc(lane, bit);
        }
    }

    /// Store one comparison predicate per lane in VCC or an SGPR. An SGPR retains a concrete
    /// mask as an ordinary word, bit `i` for lane `i`.
    pub fn write_lane_mask(
        &mut self,
        arena: &mut ExprArena,
        mask: LaneMask,
        conditions: &[ExprId],
    ) -> Result<(), EvalError> {
        let LaneMask::Sgpr(reg) = mask else {
            for (lane, &condition) in conditions.iter().enumerate() {
                self.write_vcc(lane, condition);
            }
            return Ok(());
        };
        self.check_scalar_destination(reg)?;

        // Pack known comparison results into a word; keep predicates if any bit is unknown.
        let word = conditions
            .iter()
            .enumerate()
            .try_fold(0u32, |word, (i, &bit)| {
                arena.as_bool(bit).map(|bit| word | (u32::from(bit) << i))
            });
        self.scalar[usize::from(reg.0)] = match word {
            Some(word) => ScalarValue::Word(RegValue::Ready(arena.int(i64::from(word)))),
            None => ScalarValue::LaneMask(conditions.into()),
        };
        Ok(())
    }

    /// Read a lane's predicate from VCC or an SGPR; either may hold symbolic comparisons.
    pub fn read_lane_condition(
        &self,
        arena: &mut ExprArena,
        lane: usize,
        mask: LaneMask,
    ) -> Result<ExprId, EvalError> {
        match mask {
            LaneMask::Vcc => self.read_vcc(lane),
            LaneMask::Sgpr(reg) => {
                // Read the lane's predicate, or extract its known bit.
                if let ScalarValue::LaneMask(bits) = &self.scalar[usize::from(reg.0)] {
                    return Ok(bits[lane]);
                }
                let word = self.read_sgpr_word(arena, reg)?;
                Ok(arena.bool_val((word >> lane) & 1 == 1))
            }
        }
    }

    pub fn write_vcc(&mut self, lane: usize, condition: ExprId) {
        self.vector[lane].vcc = Some(condition);
    }

    /// Write a vector register in one lane unless a load is still writing to the register.
    pub fn write_vgpr(&mut self, lane: usize, reg: Vgpr, value: ExprId) -> Result<(), EvalError> {
        self.check_vector_destination(lane, reg)?;
        self.vector[lane].values[usize::from(reg.0)] = RegValue::Ready(Word::Value(value));
        Ok(())
    }

    /// Load one input word per register of `dst` from consecutive addresses, keeping the results
    /// unreadable until a wait establishes the load's completion.
    pub(super) fn global_load(
        &mut self,
        arena: &mut ExprArena,
        global: &GlobalMemory,
        lane: usize,
        dst: &[Vgpr],
        address: GlobalAddress,
    ) -> Result<(), EvalError> {
        let start = self.global_address(arena, lane, address)?;
        let mut values = Vec::with_capacity(dst.len());
        for i in 0..dst.len() as u64 {
            let word_address = start.checked_add(4 * i).ok_or(EvalError::AddressOverflow)?;
            values.push(global.load_dword(word_address, arena)?);
        }
        self.start_vector_load(lane, dst, &values)
    }

    /// Give each register of `dst` its loaded value, unreadable until a wait establishes the
    /// load's completion.
    pub(super) fn start_vector_load(
        &mut self,
        lane: usize,
        dst: &[Vgpr],
        values: &[Word],
    ) -> Result<(), EvalError> {
        // Check every destination before changing any register.
        for &reg in dst {
            self.check_vector_destination(lane, reg)?;
        }

        for (&reg, &value) in dst.iter().zip(values) {
            self.vector[lane].values[usize::from(reg.0)] = RegValue::Pending(value);
        }
        Ok(())
    }

    /// A completed vector load makes `dst` readable in every lane.
    pub(super) fn finish_vector_load(&mut self, dst: &[Vgpr]) {
        for lane in &mut self.vector {
            for reg in dst {
                let value = &mut lane.values[usize::from(reg.0)];
                if let RegValue::Pending(loaded) = *value {
                    *value = RegValue::Ready(loaded);
                }
            }
        }
    }

    /// Store the word of each register of `src` to consecutive addresses.
    pub(super) fn global_store(
        &self,
        arena: &mut ExprArena,
        global: &mut GlobalMemory,
        lane: usize,
        src: &[Vgpr],
        address: GlobalAddress,
    ) -> Result<(), EvalError> {
        let start = self.global_address(arena, lane, address)?;
        for (i, &reg) in (0u64..).zip(src) {
            let word_address = start.checked_add(4 * i).ok_or(EvalError::AddressOverflow)?;
            global.store_dword(word_address, self.read_vgpr_word(lane, reg)?, arena)?;
        }
        Ok(())
    }

    /// Reject a register a load is still writing.
    fn check_vector_destination(&self, lane: usize, reg: Vgpr) -> Result<(), EvalError> {
        match self.vector[lane].values[usize::from(reg.0)] {
            RegValue::Pending(_) => Err(EvalError::PendingVgpr { lane, reg }),
            RegValue::Ready(_) | RegValue::Uninitialized => Ok(()),
        }
    }
}

/// Whether two words hold the same value, or the same two bf16 halves.
pub(super) fn same_word(arena: &ExprArena, a: Word, b: Word) -> bool {
    match (a, b) {
        (Word::Value(a), Word::Value(b)) => same_value(arena, a, b),
        (
            Word::Bf16 { low, high },
            Word::Bf16 {
                low: other_low,
                high: other_high,
            },
        ) => same_value(arena, low, other_low) && same_value(arena, high, other_high),
        _ => false,
    }
}

/// A concrete value as the 32-bit word it is; `None` for a symbolic or wider value.
pub(super) fn concrete_word(arena: &ExprArena, value: ExprId) -> Option<u32> {
    arena
        .as_int_const(value)
        .and_then(|value| u32::try_from(value).ok())
}

/// `value` as an f32 operand: a concrete word is the float its bits encode, a word select the
/// select of its words' floats, and a symbolic value a real; `None` for a NaN or a concrete
/// value wider than 32 bits.
pub(super) fn as_f32(arena: &mut ExprArena, value: ExprId) -> Option<ExprId> {
    if let Some(word) = arena.as_int_const(value) {
        return u32::try_from(word)
            .ok()
            .and_then(|bits| f32_from_bits(arena, bits));
    }
    if let Some((condition, then, otherwise)) = word_select(arena, value) {
        let then = as_f32(arena, then)?;
        let otherwise = as_f32(arena, otherwise)?;
        return Some(arena.select(Type::Float(Width(32)), condition, then, otherwise));
    }
    Some(value)
}

/// The f32 that `bits` encode, as an exact real; `None` for a NaN.
pub(super) fn f32_from_bits(arena: &mut ExprArena, bits: u32) -> Option<ExprId> {
    encoding::constant(arena, FloatFormat::F32, u64::from(bits))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_sgpr_keeps_a_lane_mask_as_predicates_or_as_a_word() {
        let mut arena = ExprArena::new();
        let name = arena.intern_string("a");
        let reg = Sgpr(2);
        let mask = LaneMask::Sgpr(reg);
        let mut registers = WaveRegisters::default();

        // Symbolic comparisons stay one predicate per lane, and are no word.
        let symbolic: Vec<ExprId> = (0..LANES as u64)
            .map(|lane| {
                let element = arena.input_element(name, lane);
                let zero = arena.int(0);
                arena.gt(Type::Float(Width(32)), element, zero)
            })
            .collect();
        registers
            .write_lane_mask(&mut arena, mask, &symbolic)
            .unwrap();
        let bit = registers.read_lane_condition(&mut arena, 5, mask).unwrap();
        assert_eq!(arena.display_expr(bit), "(a[5] > 0)");
        assert_eq!(registers.read_sgpr(reg), Err(EvalError::SymbolicSgpr(reg)));

        // Known results pack into a word, bit i for lane i; a later write replaces the mask.
        let known: Vec<ExprId> = (0..LANES).map(|lane| arena.bool_val(lane < 4)).collect();
        registers.write_lane_mask(&mut arena, mask, &known).unwrap();
        assert_eq!(registers.read_sgpr_word(&arena, reg), Ok(0b1111));
        let bit = registers.read_lane_condition(&mut arena, 5, mask).unwrap();
        assert_eq!(arena.as_bool(bit), Some(false));
    }

    #[test]
    fn a_pending_register_is_neither_read_nor_written() {
        let mut arena = ExprArena::new();
        let [old, loaded] = [1, 2].map(|value| arena.int(value));
        let reg = Sgpr(2);
        let pending = EvalError::PendingSgpr(reg);

        let mut registers = WaveRegisters::default();
        registers.write_sgpr(reg, old).unwrap();
        registers.start_scalar_load([reg], [loaded]).unwrap();

        assert_eq!(registers.read_sgpr(reg).unwrap_err(), pending);
        assert_eq!(registers.write_sgpr(reg, old).unwrap_err(), pending);
        assert_eq!(
            registers.start_scalar_load([reg], [old]).unwrap_err(),
            pending
        );

        registers.finish_scalar_load(&[reg]);
        assert_eq!(registers.read_sgpr(reg), Ok(loaded));
    }

    #[test]
    fn a_register_of_two_bf16_halves_is_read_only_as_a_word() {
        let mut arena = ExprArena::new();
        let name = arena.intern_string("a");
        let [low, high] = [0, 1].map(|index| arena.input_element(name, index));
        let (lane, reg) = (3, Vgpr(1));
        let pair = Word::Bf16 { low, high };

        let mut registers = WaveRegisters::default();
        registers.start_vector_load(lane, &[reg], &[pair]).unwrap();
        registers.finish_vector_load(&[reg]);

        assert_eq!(registers.read_vgpr_word(lane, reg), Ok(pair));
        let halves = EvalError::Bf16Halves { lane, reg };
        assert_eq!(registers.read_vgpr(lane, reg), Err(halves));
    }

    #[test]
    fn words_are_the_same_in_their_one_value_or_in_both_halves() {
        let mut arena = ExprArena::new();
        let name = arena.intern_string("a");
        let [a, b, c] = [0, 1, 2].map(|index| arena.input_element(name, index));
        let pair = |low, high| Word::Bf16 { low, high };

        assert!(same_word(&arena, Word::Value(a), Word::Value(a)));
        assert!(same_word(&arena, pair(a, b), pair(a, b)));
        assert!(!same_word(&arena, pair(a, b), pair(a, c)));
        assert!(!same_word(&arena, pair(a, b), pair(c, b)));
        assert!(!same_word(&arena, Word::Value(a), pair(a, a)));
    }
}
