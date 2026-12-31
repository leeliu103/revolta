//! The interpreter of one selected workgroup.

use id_collections::IdVec;
use revolta_expr::symbolic_full::ExprArena;

use crate::ir::{LoweredInstr, LoweredKernel};

use super::EvalError;
use super::arithm::evaluate_bin_op;
use super::launch::{WorkgroupLaunch, initialize_waves};
use super::scalar::KernargBuffer;
use super::wave::{LANES, WaveId, WaveState};

/// The selected workgroup's symbolic state: one `WaveState` per wave, holding registers whose
/// values are expressions of `arena`.
pub struct Interpreter<'a> {
    pub(super) arena: ExprArena,
    pub(super) kernarg: KernargBuffer<'a>,
    pub(super) waves: IdVec<WaveId, WaveState>,
}

impl<'a> Interpreter<'a> {
    /// Launch the selected workgroup with `kernarg` as the argument buffer at
    /// `launch.kernarg_address`.
    pub fn new(
        kernel: &LoweredKernel,
        launch: &WorkgroupLaunch,
        kernarg: &'a [u8],
    ) -> Result<Self, EvalError> {
        let mut arena = ExprArena::new();
        let waves = initialize_waves(kernel, launch, &mut arena)?;
        let kernarg = KernargBuffer {
            address: launch.kernarg_address,
            bytes: kernarg,
        };

        Ok(Self {
            arena,
            kernarg,
            waves,
        })
    }

    /// Execute the data effects of an instruction.
    pub fn execute_value(
        &mut self,
        wave: WaveId,
        instruction: &LoweredInstr,
    ) -> Result<(), EvalError> {
        match instruction {
            LoweredInstr::ScalarLoad { .. } => self.execute_scalar(wave, instruction),
            LoweredInstr::BinOp { .. } => {
                for lane in 0..LANES {
                    self.execute_lane(wave, lane, instruction)?;
                }
                Ok(())
            }
            LoweredInstr::GlobalLoad { .. }
            | LoweredInstr::GlobalStore { .. }
            | LoweredInstr::WaitCnt { .. }
            | LoweredInstr::EndPgm => Err(EvalError::UnsupportedInstruction),
        }
    }

    /// Execute one instruction for a lane of `wave` selected by the caller.
    pub fn execute_lane(
        &mut self,
        wave: WaveId,
        lane: usize,
        instruction: &LoweredInstr,
    ) -> Result<(), EvalError> {
        let registers = &mut self.waves[wave].registers;
        match instruction {
            LoweredInstr::BinOp {
                op,
                dst,
                src0,
                src1,
            } => {
                let result = evaluate_bin_op(&mut self.arena, registers, lane, *op, *src0, *src1)?;
                registers.write_vgpr(lane, *dst, result)
            }
            _ => Err(EvalError::UnsupportedInstruction),
        }
    }

    /// `s_wait_kmcnt outstanding`: every scalar load but the last `outstanding` completes, in
    /// issue order.
    pub(super) fn wait_km(&mut self, wave: WaveId, outstanding: usize) {
        let state = &mut self.waves[wave];
        let completed = state.km_in_flight.len().saturating_sub(outstanding);
        for dst in state.km_in_flight.drain(..completed) {
            state.registers.finish_scalar_load(&dst);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::parse::parse_kernel;
    use crate::ir::Vgpr;
    use crate::lower::lower_kernel;

    const COPY: &str = include_str!("../../../../revolta_pipeline/tests/rdna4/success/copy.s");

    #[test]
    fn the_shift_turns_each_work_item_id_into_a_byte_offset() {
        let kernel = lower_kernel(&parse_kernel(COPY, "copy").unwrap()).unwrap();
        let launch = WorkgroupLaunch {
            kernarg_address: 0x1000,
            workgroup_size: (64, 1, 1),
            workgroup_id: (0, 0, 0),
            grid_size: (1, 1, 1),
        };
        let mut interp = Interpreter::new(&kernel, &launch, &[0; 16]).unwrap();
        let shift = &kernel.instructions.as_slice()[1];

        // The second wave holds work-items 32 to 63.
        let wave = WaveId(1);
        interp.execute_value(wave, shift).unwrap();
        let offset = |lane| {
            let registers = &interp.waves[wave].registers;
            let value = registers.read_vgpr(lane, Vgpr(0)).unwrap();
            interp.arena.as_int_const(value)
        };

        assert_eq!([offset(0), offset(31)], [Some(128), Some(252)]);
    }
}
