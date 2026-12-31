//! The execution state of one wave of the selected workgroup.

use id_collections::id_type;
use revolta_expr::symbolic_full::ExprId;

use crate::ir::{InstrId, Sgpr, Vgpr};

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
}

impl WaveState {
    /// A wave at the kernel's first instruction.
    pub fn new(registers: WaveRegisters) -> Self {
        Self {
            pc: InstrId(0),
            registers,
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

    /// Read a lane's vector register, rejecting an unwritten register or a pending load's
    /// destination.
    pub fn read_vgpr(&self, lane: usize, reg: Vgpr) -> Result<ExprId, EvalError> {
        match self.vector[lane].values[usize::from(reg.0)] {
            RegValue::Ready(value) => Ok(value),
            RegValue::Pending(_) => Err(EvalError::PendingVgpr { lane, reg }),
            RegValue::Uninitialized => Err(EvalError::UninitializedVgpr { lane, reg }),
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

#[cfg(test)]
mod tests {
    use super::*;
    use revolta_expr::symbolic_full::ExprArena;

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
