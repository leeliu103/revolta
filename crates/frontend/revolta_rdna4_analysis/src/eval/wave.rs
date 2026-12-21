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

/// A register's value.
#[derive(Debug, Clone, Copy, PartialEq)]
enum RegValue {
    Uninitialized,
    Ready(ExprId),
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
    pub fn read_sgpr(&self, reg: Sgpr) -> Result<ExprId, EvalError> {
        match self.scalar[usize::from(reg.0)] {
            RegValue::Ready(value) => Ok(value),
            RegValue::Uninitialized => Err(EvalError::UninitializedSgpr(reg)),
        }
    }

    pub fn write_sgpr(&mut self, reg: Sgpr, value: ExprId) {
        self.scalar[usize::from(reg.0)] = RegValue::Ready(value);
    }

    /// Read a lane's vector register, rejecting an unwritten register.
    pub fn read_vgpr(&self, lane: usize, reg: Vgpr) -> Result<ExprId, EvalError> {
        match self.vector[lane].values[usize::from(reg.0)] {
            RegValue::Ready(value) => Ok(value),
            RegValue::Uninitialized => Err(EvalError::UninitializedVgpr { lane, reg }),
        }
    }

    pub fn write_vgpr(&mut self, lane: usize, reg: Vgpr, value: ExprId) {
        self.vector[lane].values[usize::from(reg.0)] = RegValue::Ready(value);
    }
}
