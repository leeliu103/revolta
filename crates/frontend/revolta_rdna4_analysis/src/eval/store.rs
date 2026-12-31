//! A wave's stores to global memory. A store's words are written at issue, while the event graph
//! checks their ordering.

use std::collections::BTreeMap;

use crate::ir::{InstrId, LoweredInstr};

use super::wave::{LANES, WaveId};
use super::word::Word;
use super::{EvalError, Interpreter};

impl Interpreter<'_> {
    /// Issue the store at `pc` for the lanes of `wave`. Its words enter the event graph before
    /// global memory, so a store the run rejects still appears in the graph. Two lanes storing
    /// one byte in one instruction land in no specified order, so that is a race.
    pub(super) fn execute_store(
        &mut self,
        wave: WaveId,
        pc: InstrId,
        instruction: &LoweredInstr,
    ) -> Result<(), EvalError> {
        let mut words = Vec::new();
        for lane in 0..LANES {
            for (address, word) in self.lane_store(wave, lane, instruction)? {
                words.push((lane, address, word));
            }
        }

        let writes = words
            .iter()
            .map(|&(_, address, word)| (address, word.stored()));
        self.record_store_issue(wave, pc, writes.collect());

        let mut writers: BTreeMap<u64, usize> = BTreeMap::new();
        for (lane, address, word) in words {
            // A word shares a byte with every word that starts within three bytes of it.
            let near = address.saturating_sub(3)..=address.saturating_add(3);
            if let Some((&start, &earlier)) = writers.range(near).next() {
                let (address, lanes) = (address.max(start), [earlier, lane]);
                return Err(EvalError::GlobalRace { address, lanes });
            }

            writers.insert(address, lane);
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
