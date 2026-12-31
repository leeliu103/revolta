//! Recording the execution into its event graph (`revolta_graph`), one graph thread per wave.
//! Nothing here feeds back into execution.

use revolta_graph::{
    ArrivalOrdering, AsyncOpId, ContributionKind, Effect, Footprint, GenerationCounter,
    GenerationEvidence, GenerationId, GenerationKind, GroupWait, OrdinaryAccess, ProgramPoint,
    Space, StoredValue, SyncObjectId, SyncObjectKind, ThreadIdx,
};

use crate::ir::{InstrId, LoweredInstr, Vgpr};

use super::EvalError;
use super::declarations::DS;
use super::interp::Interpreter;
use super::wave::{LANES, WaveId};

fn thread(wave: WaveId) -> ThreadIdx {
    ThreadIdx(wave.0)
}

fn point(pc: InstrId) -> ProgramPoint {
    ProgramPoint(pc.0)
}

/// One LDS word a DS instruction accesses, with the source lane and register for a write.
#[derive(Debug, Clone, Copy)]
struct LdsWord {
    address: u32,
    source: Option<(usize, Vgpr)>,
}

impl Interpreter<'_> {
    /// `wave` issues the DS instruction at `pc`: an async operation with one effect per LDS word
    /// it accesses, completed by a later `s_wait_dscnt`.
    pub(super) fn record_ds_issue(
        &mut self,
        wave: WaveId,
        pc: InstrId,
        instruction: &LoweredInstr,
    ) -> Result<AsyncOpId, EvalError> {
        let words = self.ds_words(wave, instruction)?;
        let accesses = words
            .into_iter()
            .map(|word| self.lds_access(wave, word))
            .collect::<Result<Vec<_>, _>>()?;
        let op = self.graph.async_issue(thread(wave), point(pc), DS, DS);

        for access in accesses {
            self.graph.ordinary_async_effect(op, thread(wave), access);
        }

        Ok(op)
    }

    /// The LDS words the instruction accesses in every lane, in lane order.
    fn ds_words(
        &self,
        wave: WaveId,
        instruction: &LoweredInstr,
    ) -> Result<Vec<LdsWord>, EvalError> {
        let mut words = Vec::new();
        match *instruction {
            LoweredInstr::DsStore { addr, offset, data } => {
                for lane in 0..LANES {
                    let start = self.lds_address(wave, lane, addr, u32::from(offset))?;
                    let regs = data.regs();
                    let addresses = self.lds.word_addresses(start, regs.len() as u32)?;
                    for (address, reg) in addresses.into_iter().zip(regs) {
                        words.push(LdsWord {
                            address,
                            source: Some((lane, reg)),
                        });
                    }
                }
            }
            LoweredInstr::DsLoad { dst, addr, offset } => {
                for lane in 0..LANES {
                    let start = self.lds_address(wave, lane, addr, u32::from(offset))?;
                    let count = dst.regs().len() as u32;
                    for address in self.lds.word_addresses(start, count)? {
                        words.push(LdsWord {
                            address,
                            source: None,
                        });
                    }
                }
            }
            _ => unreachable!("only DS instructions are issued to the LDS"),
        }
        Ok(words)
    }

    /// `wave`'s ordinary access of one LDS word.
    fn lds_access(&self, wave: WaveId, word: LdsWord) -> Result<OrdinaryAccess, EvalError> {
        let effect = match word.source {
            Some((lane, reg)) => {
                let stored = self.waves[wave].registers.read_vgpr_word(lane, reg)?;
                Effect::Write(stored.stored())
            }
            None => Effect::Read,
        };

        Ok(OrdinaryAccess {
            space: Space::Shared,
            footprint: Footprint::Bytes {
                addr: u64::from(word.address),
                width: 4,
            },
            effect,
        })
    }
}

impl Interpreter<'_> {
    /// `wave`'s wait on `dscnt` at `pc` left `outstanding` DS instructions and completed `ops`: a
    /// generation of the wave's wait object tracks them, then releases the wave.
    pub(super) fn record_ds_wait(
        &mut self,
        wave: WaveId,
        pc: InstrId,
        outstanding: usize,
        ops: &[AsyncOpId],
    ) {
        let wait = GroupWait {
            family: "s_wait_dscnt",
            counter: GenerationCounter::None,
            keep_pending: outstanding as u32,
        };
        self.graph.group_wait(thread(wave), point(pc), wait, ops);
    }
}

/// The kind of a global store's asynchronous operation.
const STORE: &str = "store";

impl Interpreter<'_> {
    /// `wave` issues the store at `pc`: an async operation writing each word of `writes` to
    /// global memory. No wait completes it, as the model has no `s_wait_storecnt`: any other
    /// store to one of its bytes races it, even the same wave's.
    pub(super) fn record_store_issue(
        &mut self,
        wave: WaveId,
        pc: InstrId,
        writes: Vec<(u64, StoredValue)>,
    ) {
        let op = self
            .graph
            .async_issue(thread(wave), point(pc), STORE, STORE);

        for (addr, stored) in writes {
            let access = OrdinaryAccess {
                space: Space::Global,
                footprint: Footprint::Bytes { addr, width: 4 },
                effect: Effect::Write(stored),
            };
            self.graph.ordinary_async_effect(op, thread(wave), access);
        }
    }
}

/// The workgroup's barrier, `-1` in RDNA 4's barrier instructions.
const WORKGROUP_BARRIER: SyncObjectKind = SyncObjectKind::PhasedBarrier {
    name: "workgroup-barrier",
    phase_name: "workgroup-barrier-phase",
};

/// The workgroup barrier's graph identity: its object and its phases by index, the last forming.
#[derive(Debug)]
pub(super) struct BarrierRecord {
    object: SyncObjectId,
    phases: Vec<GenerationId>,
}

impl Interpreter<'_> {
    /// The barrier's forming phase, creating the object on first use.
    fn forming_barrier_phase(&mut self) -> GenerationId {
        if self.barrier_record.is_none() {
            let object = self
                .graph
                .sync_object(WORKGROUP_BARRIER, GenerationCounter::Reusable);
            let phase0 = self.graph.open_generation(object, 0, GenerationKind::Phase);

            self.barrier_record = Some(BarrierRecord {
                object,
                phases: vec![phase0],
            });
        }
        let record = self.barrier_record.as_ref().expect("created above");
        *record.phases.last().expect("a forming phase")
    }

    /// `wave` signals the barrier at `pc`, releasing what precedes the signal.
    pub(super) fn record_barrier_signal(&mut self, wave: WaveId, pc: InstrId) {
        let phase = self.forming_barrier_phase();
        let arrival = ContributionKind::Arrival {
            count: 1,
            ordering: ArrivalOrdering::Release,
        };
        self.graph
            .contribute(thread(wave), point(pc), phase, arrival);
    }

    /// The forming phase completes, the `exited` waves counted as arrived, and the next one
    /// opens.
    pub(super) fn record_barrier_phase_complete(&mut self, exited: &[WaveId]) {
        let phase = self.forming_barrier_phase();
        self.graph
            .contribute_exited_threads(phase, exited.iter().map(|&wave| thread(wave)));
        self.graph
            .complete_generation(phase, GenerationEvidence::default());
        let record = self
            .barrier_record
            .as_mut()
            .expect("a forming phase exists");
        let index = record.phases.len() as u32;
        let next = self
            .graph
            .open_generation(record.object, index, GenerationKind::Phase);
        record.phases.push(next);
    }

    /// `wave`'s `s_barrier_wait` returns, released by completed `phase`.
    pub(super) fn record_barrier_wake(&mut self, wave: WaveId, pc: InstrId, phase: u64) {
        let record = self
            .barrier_record
            .as_ref()
            .expect("a waited phase was signaled");
        let generation = record.phases[phase as usize];
        self.graph.resume(thread(wave), point(pc), generation);
    }

    /// `wave` ends at `pc`: nothing follows in its program order.
    pub(super) fn record_exit(&mut self, wave: WaveId, pc: InstrId) {
        self.graph.exit(thread(wave), point(pc));
    }
}
