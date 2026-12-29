//! `s_barrier_signal`/`s_barrier_wait` of the workgroup barrier (RDNA 4 guide 5.6). A phase
//! completes once every wave that has not exited signaled; a wait blocks until the phase of the
//! wave's own preceding signal completes. Each wave signals once per phase, so its k-th signal
//! is phase k under every schedule.

use std::collections::HashMap;

use crate::error::BarrierMisuse;
use crate::ir::InstrId;

use super::EvalError;
use super::interp::Interpreter;
use super::wave::{Status, WaveId, WaveState};

/// The workgroup barrier's execution state.
#[derive(Debug, Default)]
pub(super) struct Barrier {
    /// Phases completed so far; the forming phase is the next one.
    completed: u64,
    /// Each wave's signal it has not yet waited for: the phase it signaled in.
    pending: HashMap<WaveId, u64>,
    /// The latest phase a wave waited for.
    waited: Option<u64>,
    /// The earliest phase a wave signaled in and exited without waiting for.
    abandoned: Option<u64>,
}

impl Interpreter<'_> {
    /// `s_barrier_signal` by `wave`: a non-blocking arrival in the forming phase.
    pub(super) fn barrier_signal(&mut self, wave: WaveId, pc: InstrId) -> Result<(), EvalError> {
        if self.barrier.pending.contains_key(&wave) {
            return Err(EvalError::BarrierMisuse(BarrierMisuse::SignalTwice));
        }
        let phase = self.barrier.completed;
        self.barrier.pending.insert(wave, phase);
        self.record_barrier_signal(wave, pc);
        self.complete_barrier_phase();
        Ok(())
    }

    /// `s_barrier_wait` by `wave`: whether it returned at once (its phase complete); else
    /// `wave` blocks until the scheduler completes the phase.
    pub(super) fn barrier_wait(&mut self, wave: WaveId, pc: InstrId) -> Result<bool, EvalError> {
        let Some(&phase) = self.barrier.pending.get(&wave) else {
            return Err(EvalError::BarrierMisuse(BarrierMisuse::WaitWithoutSignal));
        };
        self.barrier.waited = self.barrier.waited.max(Some(phase));
        self.check_abandoned_signals()?;
        if phase < self.barrier.completed {
            self.barrier.pending.remove(&wave);
            self.record_barrier_wake(wave, pc, phase);
            return Ok(true);
        }
        self.waves[wave].status = Status::AtBarrier { phase };
        Ok(false)
    }

    /// `wave` exits, possibly on a signal it did not wait for.
    pub(super) fn barrier_exit(&mut self, wave: WaveId) -> Result<(), EvalError> {
        if let Some(&phase) = self.barrier.pending.get(&wave) {
            let earlier = self.barrier.abandoned.unwrap_or(phase);
            self.barrier.abandoned = Some(earlier.min(phase));
        }
        self.check_abandoned_signals()
    }

    /// "Waves should not signal then exit - this could leave the barrier in an unusable state"
    /// (RDNA 4 guide 5.6), which matters only to a wave that still waits: none may wait for a
    /// phase a wave exited on its signal in, or for a later one.
    fn check_abandoned_signals(&self) -> Result<(), EvalError> {
        match (self.barrier.abandoned, self.barrier.waited) {
            (Some(abandoned), Some(waited)) if abandoned <= waited => {
                Err(EvalError::BarrierMisuse(BarrierMisuse::SignalThenExit))
            }
            _ => Ok(()),
        }
    }

    /// Complete the forming phase if every wave that has not exited signaled in it.
    fn complete_barrier_phase(&mut self) -> bool {
        let phase = self.barrier.completed;
        let arrived = |wave: WaveId, state: &WaveState| {
            self.barrier.pending.get(&wave) == Some(&phase) || state.status == Status::Exited
        };
        let any = self.barrier.pending.values().any(|&p| p == phase);
        if !any || !self.waves.iter().all(|(wave, state)| arrived(wave, state)) {
            return false;
        }
        let exited: Vec<WaveId> = self
            .waves
            .iter()
            .filter(|(wave, state)| {
                state.status == Status::Exited && self.barrier.pending.get(wave) != Some(&phase)
            })
            .map(|(wave, _)| wave)
            .collect();
        self.record_barrier_phase_complete(&exited);
        self.barrier.completed += 1;
        true
    }

    /// Complete a phase whose last missing waves exited, then wake every waiter whose phase
    /// completed. Returns whether either happened.
    pub(super) fn fire_barrier(&mut self) -> bool {
        let completed = self.complete_barrier_phase();
        let ready: Vec<(WaveId, u64)> = self
            .waves
            .iter()
            .filter_map(|(wave, state)| match state.status {
                Status::AtBarrier { phase } if phase < self.barrier.completed => {
                    Some((wave, phase))
                }
                _ => None,
            })
            .collect();
        for &(wave, phase) in &ready {
            let pc = self.waves[wave].pc;
            self.barrier.pending.remove(&wave);
            self.record_barrier_wake(wave, pc, phase);
            self.waves[wave].status = Status::Ready;
            self.waves[wave].pc = InstrId(pc.0 + 1);
        }
        completed || !ready.is_empty()
    }
}
