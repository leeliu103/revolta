//! DS instructions as the LDS performs them for one wave: issued in order into the wave's
//! `dscnt` queue, which `Interpreter::wait_ds` completes. Their data moves at issue; a load's or
//! lane exchange's destinations stay pending until it completes.

use std::collections::BTreeMap;

use revolta_expr::arithmetic::same_value;
use revolta_expr::symbolic_full::ExprId;

use crate::ir::{DsLoadDst, DsStoreData, InstrId, LoweredInstr, Vgpr};

use super::lds::{LdsLaneAccess, LdsRace};
use super::wave::{DsInFlight, LANES, WaveId};
use super::word::Word;
use super::{EvalError, Interpreter};

impl Interpreter<'_> {
    /// Issue the DS instruction at `pc` for the lanes of `wave`, in flight until a wait completes
    /// it. Its words enter the event graph before any lane runs, so an access the run rejects
    /// still appears in the graph.
    pub(super) fn execute_ds(
        &mut self,
        wave: WaveId,
        pc: InstrId,
        instruction: &LoweredInstr,
    ) -> Result<(), EvalError> {
        let op = self.record_ds_issue(wave, pc, instruction)?;
        let dst = match *instruction {
            LoweredInstr::DsStore { addr, offset, data } => {
                self.ds_store(wave, addr, offset, data)?;
                Vec::new()
            }
            LoweredInstr::DsLoad { dst, addr, offset } => {
                self.ds_load(wave, dst, addr, offset)?;
                dst.regs().to_vec()
            }
            LoweredInstr::DsBPermute {
                dst,
                addr,
                src,
                offset,
            } => {
                self.ds_bpermute(wave, dst, addr, src, offset)?;
                vec![dst]
            }
            _ => unreachable!("only DS instructions are issued to the LDS"),
        };
        let instruction = DsInFlight { op, dst };
        self.waves[wave].ds_in_flight.push_back(instruction);
        Ok(())
    }

    /// `lane`'s byte address: its address VGPR plus `offset`.
    pub(super) fn lds_address(
        &self,
        wave: WaveId,
        lane: usize,
        address_reg: Vgpr,
        offset: u32,
    ) -> Result<u64, EvalError> {
        let registers = &self.waves[wave].registers;
        let base = registers.read_concrete_address_vgpr(&self.arena, lane, address_reg)?;
        Ok(u64::from(base) + u64::from(offset))
    }

    /// Load every lane's words, pending until `dscnt` establishes the load's completion.
    fn ds_load(
        &mut self,
        wave: WaveId,
        dst: DsLoadDst,
        address_reg: Vgpr,
        offset: u16,
    ) -> Result<(), EvalError> {
        let destination_regs = dst.regs();
        let word_count = destination_regs.len() as u32;
        for lane in 0..LANES {
            let start_address = self.lds_address(wave, lane, address_reg, u32::from(offset))?;
            let loaded_values = self.lds.read(start_address, word_count)?;
            let loaded_words: Vec<Word> = loaded_values.into_iter().map(Word::Value).collect();
            let registers = &mut self.waves[wave].registers;
            registers.start_vector_load(lane, destination_regs, &loaded_words)?;
        }
        Ok(())
    }

    /// Gather register values across the wave's lanes, pending until `dscnt` establishes the
    /// exchange's completion.
    fn ds_bpermute(
        &mut self,
        wave: WaveId,
        dst: Vgpr,
        addr: Vgpr,
        src: Vgpr,
        offset: u16,
    ) -> Result<(), EvalError> {
        let registers = &mut self.waves[wave].registers;
        let mut values = Vec::with_capacity(LANES);

        // Read every source before changing destinations, which may overlap `addr` or `src`.
        for lane in 0..LANES {
            let address = registers.read_concrete_address_vgpr(&self.arena, lane, addr)?;
            // RDNA 4 uses index bits [6:2] to select the source lane; no LDS memory is accessed.
            let source_lane = ((address.wrapping_add(u32::from(offset)) >> 2) & 31) as usize;
            values.push((lane, registers.read_vgpr(source_lane, src)?));
        }

        for (lane, value) in values {
            registers.start_vector_load(lane, &[dst], &[Word::Value(value)])?;
        }
        Ok(())
    }

    /// Store every lane's words, lane after lane. Two lanes storing one word in one instruction
    /// land in no specified order, so that is a race unless they store the same value.
    fn ds_store(
        &mut self,
        wave: WaveId,
        address_reg: Vgpr,
        offset: u16,
        data: DsStoreData,
    ) -> Result<(), EvalError> {
        let pc = self.waves[wave].pc;
        let mut writers: BTreeMap<u32, (LdsLaneAccess, ExprId)> = BTreeMap::new();
        for lane in 0..LANES {
            let access = LdsLaneAccess { wave, lane, pc };
            let start_address = self.lds_address(wave, lane, address_reg, u32::from(offset))?;
            let registers = &self.waves[wave].registers;
            let mut values = Vec::new();
            for source_reg in data.regs() {
                let value = registers.read_vgpr(lane, source_reg)?;
                values.push(value);
            }
            let addresses = self
                .lds
                .word_addresses(start_address, values.len() as u32)?;
            for (address, &value) in addresses.into_iter().zip(&values) {
                if let Some((earlier, stored)) = writers.insert(address, (access, value))
                    && earlier.lane != lane
                    && !same_value(&self.arena, stored, value)
                {
                    let race = LdsRace {
                        address,
                        earlier,
                        later: access,
                    };
                    return Err(EvalError::LdsRace(race));
                }
            }
            self.lds.write(start_address, &values)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::WorkgroupLaunch;
    use crate::frontend::parse::parse_kernel;
    use crate::ir::LoweredKernel;
    use crate::lower::lower_kernel;

    const COPY: &str = include_str!("../../../../revolta_pipeline/tests/rdna4/success/copy.s");

    /// The second wave holds work-items 32 to 63.
    const WAVE: WaveId = WaveId(1);
    const LAUNCH: WorkgroupLaunch = WorkgroupLaunch {
        kernarg_address: 0x1000,
        workgroup_size: (64, 1, 1),
        workgroup_id: (0, 0, 0),
        grid_size: (1, 1, 1),
    };

    /// The copy kernel with 512 bytes of LDS and `lines` behind its shift, which leaves each
    /// work-item's ID times four in v0.
    fn kernel(lines: &[&str]) -> LoweredKernel {
        let shift = "v_lshlrev_b32_e32 v0, 2, v0";
        let source = COPY
            .replace(
                ".amdhsa_group_segment_fixed_size 0",
                ".amdhsa_group_segment_fixed_size 512",
            )
            .replace(shift, &format!("{shift}\n\t{}", lines.join("\n\t")));
        lower_kernel(&parse_kernel(&source, "copy").unwrap()).unwrap()
    }

    /// Step the second wave through `lines`: the wave's state, or why it stopped.
    fn run(lines: &[&str]) -> Result<Interpreter<'static>, EvalError> {
        let kernel = kernel(lines);
        let provenance = crate::analysis::provenance(&kernel, &LAUNCH);
        let mut interp = Interpreter::new(&kernel, &LAUNCH, &[0; 16], &[], provenance).unwrap();
        for _ in 0..lines.len() + 2 {
            interp.step(WAVE, &kernel)?;
        }
        Ok(interp)
    }

    #[test]
    fn a_store_is_in_flight_until_its_wait() {
        let store = ["v_mov_b32_e32 v1, 1.0", "ds_store_b32 v0, v1"];
        let issued = run(&store).unwrap();
        assert_eq!(issued.waves[WAVE].ds_in_flight.len(), 1);

        let waited = run(&[store[0], store[1], "s_wait_dscnt 0x0"]).unwrap();
        assert!(waited.waves[WAVE].ds_in_flight.is_empty());
    }

    #[test]
    fn records_a_store_and_the_wait_that_completes_it() {
        let dump = |lines: &[&str]| {
            let interp = run(lines).unwrap();
            interp.finish(revolta_graph::Terminal::Completed).0.dump()
        };
        let store = ["v_mov_b32_e32 v1, 1.0", "ds_store_b32 v0, v1"];

        // One write per lane, from work-item 32's word at 0x80 on.
        let waited = dump(&[store[0], store[1], "s_wait_dscnt 0x0"]);
        assert!(
            waited
                .contains("op a0 ds issuer=t1 pc3 issue=e0 complete=e33 tracking=[g0] effects=32")
        );
        assert!(waited.contains("e1 a0 pc3 write ordinary shared by t1 [0x80,+4)"));
        assert!(waited.contains(r#"object o0 wait-groups t1 family="s_wait_dscnt""#));

        // Without a wait the store stays incomplete, until the wave ends.
        assert!(dump(&store).contains("complete=- tracking=[]"));
        let ended = dump(&[store[0], store[1], "s_endpgm"]);
        assert!(ended.contains("complete=e33 tracking=[g0]"));

        // Every lane stores the same 0 at address 0: one write.
        let uniform = dump(&["v_mov_b32_e32 v2, 0", "ds_store_b32 v2, v2"]);
        assert!(uniform.contains("effects=1"));
    }

    #[test]
    fn a_load_reads_the_stored_word_and_is_pending_until_its_wait() {
        let lines = [
            "v_mov_b32_e32 v1, 7",
            "ds_store_b32 v0, v1",
            "ds_load_b32 v2, v0",
            "s_wait_dscnt 0x1",
        ];
        let loaded = |interp: &Interpreter| {
            let word = interp.waves[WAVE].registers.read_vgpr(0, Vgpr(2));
            word.map(|word| interp.arena.as_int_const(word))
        };

        // The partial wait completes the store alone.
        let pending = EvalError::PendingVgpr {
            lane: 0,
            reg: Vgpr(2),
        };
        assert_eq!(loaded(&run(&lines).unwrap()), Err(pending));

        let waited = run(&[lines[0], lines[1], lines[2], "s_wait_dscnt 0x0"]).unwrap();
        assert_eq!(loaded(&waited), Ok(Some(7)));
        let dump = waited.finish(revolta_graph::Terminal::Completed).0.dump();
        assert!(dump.contains("pc4 read ordinary shared by t1 [0x80,+4)"));

        // No wave has written the word 256 bytes on.
        let unwritten = EvalError::UninitializedLds { address: 384 };
        assert_eq!(
            run(&["ds_load_b32 v2, v0 offset:256"]).err(),
            Some(unwritten)
        );
    }

    #[test]
    fn a_lane_exchange_reads_the_lane_its_index_selects() {
        // v1 is each lane's byte index with bit 2 flipped: the index of the lane next to it.
        let exchanged = |exchange: &str, reg: u8, lane: usize| {
            let lines = ["v_xor_b32_e32 v1, 4, v0", exchange, "s_wait_dscnt 0x0"];
            let interp = run(&lines).unwrap();
            let word = interp.waves[WAVE].registers.read_vgpr(lane, Vgpr(reg));
            interp.arena.as_int_const(word.unwrap())
        };

        // Work-item 32's index 132 selects lane 33 modulo 32, which holds 4 * 33.
        assert_eq!(exchanged("ds_bpermute_b32 v2, v1, v0", 2, 0), Some(132));
        assert_eq!(exchanged("ds_bpermute_b32 v2, v1, v0", 2, 5), Some(144));

        // The offset is added first: lane 31 reads lane 30 + 2, which wraps to lane 0.
        let offset = "ds_bpermute_b32 v2, v1, v0 offset:8";
        assert_eq!(exchanged(offset, 2, 31), Some(128));

        // Every lane's data is read before any lane is written.
        assert_eq!(exchanged("ds_bpermute_b32 v0, v1, v0", 0, 5), Some(144));

        // An index register no word was written to selects no lane.
        let unwritten = EvalError::UninitializedVgpr {
            lane: 0,
            reg: Vgpr(3),
        };
        assert_eq!(run(&["ds_bpermute_b32 v2, v3, v0"]).err(), Some(unwritten));
    }

    #[test]
    fn a_lane_exchange_is_pending_until_its_wait_and_accesses_no_lds_word() {
        let lines = ["v_xor_b32_e32 v1, 4, v0", "ds_bpermute_b32 v2, v1, v0"];
        let issued = run(&lines).unwrap();
        let pending = EvalError::PendingVgpr {
            lane: 0,
            reg: Vgpr(2),
        };
        let exchanged = issued.waves[WAVE].registers.read_vgpr(0, Vgpr(2));
        assert_eq!(exchanged.err(), Some(pending));
        assert_eq!(issued.waves[WAVE].ds_in_flight.len(), 1);

        let waited = run(&[lines[0], lines[1], "s_wait_dscnt 0x0"]).unwrap();
        assert!(waited.waves[WAVE].ds_in_flight.is_empty());
        let dump = waited.finish(revolta_graph::Terminal::Completed).0.dump();
        assert!(
            dump.contains("op a0 ds issuer=t1 pc3 issue=e0 complete=e1 tracking=[g0] effects=0")
        );
    }

    #[test]
    fn rejects_stores_outside_the_lds_and_lanes_racing_for_a_word() {
        // Work-item 32's word at 128 plus 512 lies past the 512 bytes.
        let outside = EvalError::LdsAccess {
            address: 640,
            size: 512,
        };
        assert_eq!(
            run(&["ds_store_b32 v0, v0 offset:512"]).err(),
            Some(outside)
        );

        // Every lane stores its own v0 at address 0.
        let access = |lane| LdsLaneAccess {
            wave: WAVE,
            lane,
            pc: InstrId(3),
        };
        let race = EvalError::LdsRace(LdsRace {
            address: 0,
            earlier: access(0),
            later: access(1),
        });
        let racing = ["v_mov_b32_e32 v2, 0", "ds_store_b32 v2, v0"];
        assert_eq!(run(&racing).err(), Some(race));

        // Every lane stores the same 0 there.
        assert!(run(&["v_mov_b32_e32 v2, 0", "ds_store_b32 v2, v2"]).is_ok());
    }
}
