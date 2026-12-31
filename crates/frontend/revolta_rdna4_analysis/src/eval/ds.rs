//! DS instructions as the LDS performs them for one wave: issued in order into the wave's
//! `dscnt` queue, which `Interpreter::wait_ds` completes. Their data moves at issue; a load's
//! destinations stay pending until it completes.

use std::collections::BTreeMap;

use crate::ir::{DsLoadDst, DsStoreData, InstrId, LoweredInstr, Vgpr};

use super::lds::{LdsLaneAccess, LdsRace};
use super::wave::{DsInFlight, LANES, WaveId};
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
            let registers = &mut self.waves[wave].registers;
            registers.start_vector_load(lane, destination_regs, &loaded_values)?;
        }
        Ok(())
    }

    /// Store every lane's words, lane after lane. Two lanes storing one word in one instruction
    /// land in no specified order, so that is a race.
    fn ds_store(
        &mut self,
        wave: WaveId,
        address_reg: Vgpr,
        offset: u16,
        data: DsStoreData,
    ) -> Result<(), EvalError> {
        let pc = self.waves[wave].pc;
        let mut writers: BTreeMap<u32, LdsLaneAccess> = BTreeMap::new();
        for lane in 0..LANES {
            let access = LdsLaneAccess { wave, lane, pc };
            let start_address = self.lds_address(wave, lane, address_reg, u32::from(offset))?;
            let registers = &self.waves[wave].registers;
            let mut values = Vec::new();
            for source_reg in data.regs() {
                let value = registers.read_vgpr_word(lane, source_reg)?;
                values.push(value);
            }
            let addresses = self
                .lds
                .word_addresses(start_address, values.len() as u32)?;
            for address in addresses {
                if let Some(earlier) = writers.insert(address, access) {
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
        dynamic_lds_bytes: 0,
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

    /// Lines that leave in v1 a slot of four words to each lane, sixteen times its index, and
    /// in v[4:7] the lane's four words.
    const SLOTS: [&str; 6] = [
        "v_and_b32_e32 v1, 0x7c, v0",
        "v_lshlrev_b32_e32 v1, 2, v1",
        "v_mov_b32_e32 v4, v0",
        "v_mov_b32_e32 v5, v1",
        "v_mov_b32_e32 v6, 6",
        "v_mov_b32_e32 v7, 7",
    ];

    #[test]
    fn records_a_128_bit_store() {
        let interp = run(&[&SLOTS[..], &["ds_store_b128 v1, v[4:7]"]].concat()).unwrap();
        let dump = interp.finish(revolta_graph::Terminal::Completed).0.dump();

        // Four writes per lane, from work-item 32's words at 0 on; no wait completes them.
        let issue = "op a0 ds issuer=t1 pc8 issue=e0 complete=- tracking=[] effects=128";
        assert!(dump.contains(issue));
        assert!(dump.contains("e1 a0 pc8 write ordinary shared by t1 [0x0,+4)"));
    }

    #[test]
    fn a_wait_on_dscnt_completes_the_stores_in_flight() {
        let store = "ds_store_b128 v1, v[4:7]";
        let stores = [&SLOTS[..], &[store, store]].concat();
        let in_flight = |wait: &str| {
            let waited = run(&[&stores[..], &[wait]].concat()).unwrap();
            waited.waves[WAVE].ds_in_flight.len()
        };

        // A wait leaves at most its count in flight, the youngest.
        assert_eq!(in_flight("s_wait_dscnt 0x1"), 1);
        assert_eq!(in_flight("s_wait_dscnt 0x0"), 0);
    }

    #[test]
    fn records_the_wait_that_completes_a_store() {
        let lines = [
            &SLOTS[..],
            &["ds_store_b128 v1, v[4:7]", "s_wait_dscnt 0x0"],
        ]
        .concat();
        let interp = run(&lines).unwrap();
        let dump = interp.finish(revolta_graph::Terminal::Completed).0.dump();

        let issue = "op a0 ds issuer=t1 pc8 issue=e0 complete=e129 tracking=[g0] effects=128";
        assert!(dump.contains(issue));
        assert!(dump.contains(r#"object o0 wait-groups t1 family="s_wait_dscnt""#));
    }

    #[test]
    fn a_128_bit_load_reads_four_words_and_is_pending_until_its_wait() {
        let (store, load) = ("ds_store_b128 v1, v[4:7]", "ds_load_b128 v[8:11], v1");
        let lines = [&SLOTS[..], &[store, load]].concat();
        // Lane 3 is work-item 35: its slot starts at byte 48.
        let loaded = |interp: &Interpreter, reg| {
            let word = interp.waves[WAVE].registers.read_vgpr(3, Vgpr(reg));
            word.map(|word| interp.arena.as_int_const(word))
        };

        // The partial wait completes the store alone.
        let pending = EvalError::PendingVgpr {
            lane: 3,
            reg: Vgpr(8),
        };
        let partly = run(&[&lines[..], &["s_wait_dscnt 0x1"]].concat()).unwrap();
        assert_eq!(loaded(&partly, 8), Err(pending));

        let waited = run(&[&lines[..], &["s_wait_dscnt 0x0"]].concat()).unwrap();
        let words = [8, 9, 10, 11].map(|reg| loaded(&waited, reg));
        let stored = [140, 48, 6, 7].map(|word| Ok(Some(word)));
        assert_eq!(words, stored);
        let dump = waited.finish(revolta_graph::Terminal::Completed).0.dump();
        assert!(dump.contains("pc9 read ordinary shared by t1 [0x0,+4)"));

        // No wave has written the words.
        let unwritten = EvalError::UninitializedLds { address: 0 };
        assert_eq!(run(&[&SLOTS[..], &[load]].concat()).err(), Some(unwritten));
    }

    #[test]
    fn the_lds_is_the_fixed_segment_and_the_dynamic_bytes_of_the_launch() {
        let lines = [&SLOTS[..], &["ds_store_b128 v1, v[4:7] offset:16"]].concat();
        let kernel = kernel(&lines);
        let stepped = |dynamic_lds_bytes| {
            let launch = WorkgroupLaunch {
                dynamic_lds_bytes,
                ..LAUNCH
            };
            let provenance = crate::analysis::provenance(&kernel, &launch);
            let mut interp = Interpreter::new(&kernel, &launch, &[0; 16], &[], provenance)?;
            (0..lines.len() + 2).try_for_each(|_| interp.step(WAVE, &kernel))
        };

        // Lane 31's slot at 496 plus 16 lies past the 512 fixed bytes, and inside 16 more.
        let outside = EvalError::LdsAccess {
            address: 512,
            size: 512,
        };
        assert_eq!(stepped(0), Err(outside));
        assert_eq!(stepped(16), Ok(()));

        // RDNA 4 gives a workgroup at most 64 KiB.
        let Err(EvalError::Launch { message }) = stepped(64 * 1024) else {
            panic!("expected a launch error");
        };
        assert!(message.contains("total at most 64 KiB"));
    }

    #[test]
    fn rejects_lanes_racing_for_a_word_of_a_128_bit_store() {
        // Four bytes apart, lane 1's first word lands on lane 0's second one.
        let access = |lane| LdsLaneAccess {
            wave: WAVE,
            lane,
            pc: InstrId(9),
        };
        let race = EvalError::LdsRace(LdsRace {
            address: 4,
            earlier: access(0),
            later: access(1),
        });
        let close = ["v_and_b32_e32 v8, 0x7c, v0", "ds_store_b128 v8, v[4:7]"];
        assert_eq!(run(&[&SLOTS[..], &close].concat()).err(), Some(race));

        // Lanes that store the same four words at address 0 race too.
        let same = [
            "v_mov_b32_e32 v2, 0",
            "v_mov_b32_e32 v3, 0",
            "v_mov_b32_e32 v4, 0",
            "v_mov_b32_e32 v5, 0",
            "ds_store_b128 v2, v[2:5]",
        ];
        assert!(matches!(run(&same).err(), Some(EvalError::LdsRace(_))));
    }
}
