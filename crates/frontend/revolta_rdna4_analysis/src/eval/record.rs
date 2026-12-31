//! Recording the execution into its event graph (`revolta_graph`), one graph thread per wave.
//! Nothing here feeds back into execution.

use revolta_graph::{
    AsyncOpId, Effect, Footprint, GenerationCounter, GroupWait, OrdinaryAccess, ProgramPoint,
    Space, ThreadIdx,
};

use crate::ir::{InstrId, LoweredInstr, Vgpr};

use super::EvalError;
use super::interp::Interpreter;
use super::wave::{LANES, WaveId};

/// The kind of a DS instruction's asynchronous operation.
const DS: &str = "ds";

fn thread(wave: WaveId) -> ThreadIdx {
    ThreadIdx(wave.0)
}

fn point(pc: InstrId) -> ProgramPoint {
    ProgramPoint(pc.0)
}

/// One LDS word a DS instruction stores, with its source lane and register.
#[derive(Debug, Clone, Copy)]
struct LdsWord {
    address: u32,
    source: (usize, Vgpr),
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
                            source: (lane, reg),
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
        let (lane, reg) = word.source;
        let stored = self.waves[wave].registers.read_vgpr_word(lane, reg)?;
        let effect = Effect::Write(stored.stored());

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

impl Interpreter<'_> {
    /// `wave` ends at `pc`: nothing follows in its program order.
    pub(super) fn record_exit(&mut self, wave: WaveId, pc: InstrId) {
        self.graph.exit(thread(wave), point(pc));
    }
}
