//! The execution state of one wave of the selected workgroup.

use std::collections::VecDeque;

use id_collections::id_type;
use revolta_expr::arithmetic::encoding::{self, FloatFormat};
use revolta_expr::symbolic_full::{ExprArena, ExprId};

use crate::ir::{InstrId, Sgpr, Vgpr, Vop3Src};

use super::EvalError;

/// The lanes of a wave: gfx1201 compute kernels run 32-lane waves (`wavefront_size32`).
pub(crate) const LANES: usize = 32;

/// RDNA 4 has SGPRs s0 to s105.
const SGPRS: usize = 106;

/// A wave of the selected workgroup, identified by its index.
/// Wave `w` holds work-items `32w` to `32w + 31`.
#[id_type]
pub struct WaveId(pub u32);

/// A wave's state; its `WaveId` is its index in the wave table, so the state does not store it.
#[derive(Debug)]
pub struct WaveState {
    pub pc: InstrId,
    pub registers: WaveRegisters,
    /// The destinations of each scalar load `kmcnt` counts that no wait has completed, oldest
    /// first.
    pub km_in_flight: VecDeque<Vec<Sgpr>>,
}

impl WaveState {
    /// A wave at the kernel's first instruction.
    pub fn new(registers: WaveRegisters) -> Self {
        Self {
            pc: InstrId(0),
            registers,
            km_in_flight: VecDeque::new(),
        }
    }
}

/// A register's value; a pending value is a load's result, which the wave may neither read nor
/// overwrite before a wait completes the load.
#[derive(Debug, Clone, Copy, PartialEq)]
enum RegValue {
    Uninitialized,
    Ready(ExprId),
    Pending(ExprId),
}

/// A wave's registers: one value per SGPR, and one per VGPR in each lane.
#[derive(Debug)]
pub struct WaveRegisters {
    scalar: [RegValue; SGPRS],
    vector: Vec<LaneRegisters>,
}

#[derive(Debug, Clone)]
struct LaneRegisters {
    values: [RegValue; 256],
}

impl Default for WaveRegisters {
    fn default() -> Self {
        let lane = LaneRegisters {
            values: [RegValue::Uninitialized; 256],
        };
        Self {
            scalar: [RegValue::Uninitialized; SGPRS],
            vector: vec![lane; LANES],
        }
    }
}

impl WaveRegisters {
    /// Read an initialized scalar value whose load has completed.
    pub fn read_sgpr(&self, reg: Sgpr) -> Result<ExprId, EvalError> {
        match self.scalar[usize::from(reg.0)] {
            RegValue::Ready(value) => Ok(value),
            RegValue::Pending(_) => Err(EvalError::PendingSgpr(reg)),
            RegValue::Uninitialized => Err(EvalError::UninitializedSgpr(reg)),
        }
    }

    /// Write a scalar register unless a load is still writing to it.
    pub fn write_sgpr(&mut self, reg: Sgpr, value: ExprId) -> Result<(), EvalError> {
        self.check_scalar_destination(reg)?;
        self.scalar[usize::from(reg.0)] = RegValue::Ready(value);
        Ok(())
    }

    /// Allow a write to replace a value, but not an unfinished load.
    fn check_scalar_destination(&self, reg: Sgpr) -> Result<(), EvalError> {
        match self.scalar[usize::from(reg.0)] {
            RegValue::Pending(_) => Err(EvalError::PendingSgpr(reg)),
            RegValue::Ready(_) | RegValue::Uninitialized => Ok(()),
        }
    }

    /// Keep loaded values unreadable until a wait establishes their completion.
    pub fn start_scalar_load<const N: usize>(
        &mut self,
        dst: [Sgpr; N],
        values: [ExprId; N],
    ) -> Result<(), EvalError> {
        // Check every destination before changing any register.
        for reg in dst {
            self.check_scalar_destination(reg)?;
        }

        for (reg, value) in dst.into_iter().zip(values) {
            self.scalar[usize::from(reg.0)] = RegValue::Pending(value);
        }
        Ok(())
    }

    /// A completed scalar load makes `dst` readable; the stored expression stays the same.
    pub fn finish_scalar_load(&mut self, dst: &[Sgpr]) {
        for reg in dst {
            let value = &mut self.scalar[usize::from(reg.0)];
            if let RegValue::Pending(loaded) = *value {
                *value = RegValue::Ready(loaded);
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

    /// Read a lane's vector register, rejecting an unwritten register or a pending load's
    /// destination.
    pub fn read_vgpr(&self, lane: usize, reg: Vgpr) -> Result<ExprId, EvalError> {
        match self.vector[lane].values[usize::from(reg.0)] {
            RegValue::Ready(value) => Ok(value),
            RegValue::Pending(_) => Err(EvalError::PendingVgpr { lane, reg }),
            RegValue::Uninitialized => Err(EvalError::UninitializedVgpr { lane, reg }),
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

    /// Write a vector register in one lane unless a load is still writing to the register.
    pub fn write_vgpr(&mut self, lane: usize, reg: Vgpr, value: ExprId) -> Result<(), EvalError> {
        self.check_vector_destination(lane, reg)?;
        self.vector[lane].values[usize::from(reg.0)] = RegValue::Ready(value);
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

/// A concrete value as the 32-bit word it is; `None` for a symbolic or wider value.
pub(super) fn concrete_word(arena: &ExprArena, value: ExprId) -> Option<u32> {
    arena
        .as_int_const(value)
        .and_then(|value| u32::try_from(value).ok())
}

/// `value` as an f32 operand: a concrete word is the float its bits encode, and a symbolic value
/// a real; `None` for a NaN or a concrete value wider than 32 bits.
pub(super) fn as_f32(arena: &mut ExprArena, value: ExprId) -> Option<ExprId> {
    if let Some(word) = arena.as_int_const(value) {
        return u32::try_from(word)
            .ok()
            .and_then(|bits| f32_from_bits(arena, bits));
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
}
