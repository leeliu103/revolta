//! The interpreter of one selected workgroup.

use id_collections::IdVec;
use revolta_expr::symbolic_full::ExprArena;

use crate::ir::LoweredKernel;

use super::EvalError;
use super::launch::{WorkgroupLaunch, initialize_waves};
use super::scalar::KernargBuffer;
use super::wave::{WaveId, WaveState};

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
