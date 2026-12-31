//! A wave's stores to global memory. A store's words are written at issue, while the event graph
//! checks their ordering.

use crate::ir::{InstrId, LoweredInstr};

use super::wave::{LANES, WaveId};
use super::word::Word;
use super::{EvalError, Interpreter};

impl Interpreter<'_> {
    /// Issue the store at `pc` for the lanes of `wave`. Its words enter the event graph before
    /// global memory, so a store the run rejects still appears in the graph.
    pub(super) fn execute_store(
        &mut self,
        wave: WaveId,
        pc: InstrId,
        instruction: &LoweredInstr,
    ) -> Result<(), EvalError> {
        let mut words = Vec::new();
        for lane in 0..LANES {
            words.extend(self.lane_store(wave, lane, instruction)?);
        }

        let writes = words
            .iter()
            .map(|&(address, word)| (address, word.stored()));
        self.record_store_issue(wave, pc, writes.collect());

        for (address, word) in words {
            self.global.store_dword(address, word, &mut self.arena)?;
        }
        Ok(())
    }

    /// The words `lane` stores, each with the global address of its first byte.
    fn lane_store(
        &self,
        wave: WaveId,
        lane: usize,
        instruction: &LoweredInstr,
    ) -> Result<Vec<(u64, Word)>, EvalError> {
        match *instruction {
            LoweredInstr::GlobalStore { src, address } => {
                let registers = &self.waves[wave].registers;
                registers.global_store_words(&self.arena, lane, &src.regs(), address)
            }
            LoweredInstr::BufferStore { src, address } => {
                self.buffer_store_words(wave, lane, address, src.regs())
            }
            _ => unreachable!("only stores are issued to global memory"),
        }
    }
}
