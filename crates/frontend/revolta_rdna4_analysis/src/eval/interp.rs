//! The interpreter of one selected workgroup.

use id_collections::IdVec;
use revolta_expr::FullOutputs;
use revolta_expr::symbolic_full::ExprArena;
use revolta_graph::{EventGraph, GraphBuilder, Provenance};

use crate::ir::{BranchCondition, InstrId, LoweredInstr, LoweredKernel};

use super::EvalError;
use super::arithm::{evaluate_bin_op, evaluate_dual_half, evaluate_ternary_op, evaluate_unary_op};
use super::barrier::Barrier;
use super::declarations::declare_orders;
use super::global::{ArrayDef, GlobalMemory};
use super::launch::{WorkgroupLaunch, initialize_waves};
use super::lds::Lds;
use super::record::BarrierRecord;
use super::scalar::KernargBuffer;
use super::wave::{LANES, Status, WaveId, WaveState};
use super::wmma::execute_wmma_16x16x16_f16;

/// The selected workgroup's symbolic state: one `WaveState` per wave, holding registers whose
/// values are expressions of `arena`, plus the execution's event graph.
pub(crate) struct Interpreter<'a> {
    pub(super) arena: ExprArena,
    pub(super) kernarg: KernargBuffer<'a>,
    pub(super) global: GlobalMemory,
    pub(super) lds: Lds,
    pub(super) waves: IdVec<WaveId, WaveState>,
    pub(super) barrier: Barrier,
    pub(super) graph: GraphBuilder,
    pub(super) barrier_record: Option<BarrierRecord>,
}

/// How the execution of the selected workgroup ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Terminal {
    /// Every wave executed `s_endpgm`.
    Completed,
    /// `wave` could not execute the instruction at `pc`, which ended the run.
    Aborted {
        wave: WaveId,
        pc: InstrId,
        error: EvalError,
    },
}

impl<'a> Interpreter<'a> {
    /// Launch the selected workgroup with `kernarg` as the argument buffer at
    /// `launch.kernarg_address` and `arrays` in global memory, recording the execution's graph
    /// under `provenance`.
    pub(crate) fn new(
        kernel: &LoweredKernel,
        launch: &WorkgroupLaunch,
        kernarg: &'a [u8],
        arrays: &[ArrayDef],
        provenance: Provenance,
    ) -> Result<Self, EvalError> {
        let mut arena = ExprArena::new();
        let waves = initialize_waves(kernel, launch, &mut arena)?;
        let kernarg = KernargBuffer {
            address: launch.kernarg_address,
            bytes: kernarg,
        };
        let global = GlobalMemory::new(arrays, &kernarg, &mut arena)?;
        let lds_size = kernel
            .descriptor
            .get("group_segment_fixed_size")
            .and_then(|&size| u32::try_from(size).ok())
            .and_then(|size| size.checked_add(launch.dynamic_lds_bytes))
            // RDNA 4 gives a workgroup up to 64 KiB of LDS.
            .filter(|&size| size <= 64 * 1024)
            .ok_or_else(|| EvalError::Launch {
                message: "expected .amdhsa_group_segment_fixed_size and the dynamic LDS to \
                          total at most 64 KiB"
                    .into(),
            })?;
        let mut graph = GraphBuilder::new(provenance, waves.len() as u32);
        declare_orders(&mut graph);

        Ok(Self {
            arena,
            kernarg,
            global,
            lds: Lds::new(lds_size),
            waves,
            barrier: Barrier::default(),
            graph,
            barrier_record: None,
        })
    }

    /// Run each ready wave until it exits or waits at the barrier, completing a barrier phase
    /// once every wave that has not exited signaled; stop at the first instruction a wave cannot
    /// execute. `kernel` must be the kernel `new` launched.
    pub(crate) fn run(&mut self, kernel: &LoweredKernel) -> Terminal {
        loop {
            if let Some(wave) = self.next_ready() {
                let pc = self.waves[wave].pc;
                if let Err(error) = self.step(wave, kernel) {
                    return Terminal::Aborted { wave, pc, error };
                }
            } else if !self.fire_barrier() {
                return Terminal::Completed;
            }
        }
    }

    fn next_ready(&self) -> Option<WaveId> {
        self.waves
            .iter()
            .find(|(_, state)| state.status == Status::Ready)
            .map(|(wave, _)| wave)
    }

    /// Execute the instruction at `wave`'s pc and move past it, or to a taken branch's target.
    pub(super) fn step(&mut self, wave: WaveId, kernel: &LoweredKernel) -> Result<(), EvalError> {
        let pc = self.waves[wave].pc;
        let instruction = kernel
            .instructions
            .get(pc)
            .ok_or(EvalError::MissingEndPgm)?;
        let mut next = InstrId(pc.0 + 1);
        match instruction {
            LoweredInstr::EndPgm => {
                self.barrier_exit(wave)?;
                self.record_exit(wave, pc);
                self.waves[wave].status = Status::Exited;
                return Ok(());
            }
            LoweredInstr::BarrierSignal => self.barrier_signal(wave, pc)?,
            LoweredInstr::BarrierWait => {
                if !self.barrier_wait(wave, pc)? {
                    return Ok(()); // pc advances when the phase completes
                }
            }
            LoweredInstr::CondBranch { condition, target } => {
                if self.branch_taken(wave, *condition)? {
                    next = *target;
                }
            }
            // A wave that gave up its VGPRs may only end (RDNA 4 guide 3.3.2.1).
            LoweredInstr::DeallocVgprs => {
                if kernel.instructions.get(next) != Some(&LoweredInstr::EndPgm) {
                    return Err(EvalError::RunsOnAfterDeallocVgprs);
                }
            }
            LoweredInstr::MovScalar32 { .. }
            | LoweredInstr::ScalarOp32 { .. }
            | LoweredInstr::ScalarUnary32 { .. }
            | LoweredInstr::ScalarUnaryF32 { .. }
            | LoweredInstr::ScalarMulF32 { .. }
            | LoweredInstr::AddScalar64 { .. }
            | LoweredInstr::ShiftScalar64 { .. }
            | LoweredInstr::ScalarCmp { .. }
            | LoweredInstr::WaitCnt { .. }
            | LoweredInstr::Nop => self.execute_scalar(wave, instruction)?,
            LoweredInstr::DsStore { .. } | LoweredInstr::DsLoad { .. } => {
                self.execute_ds(wave, pc, instruction)?;
            }
            LoweredInstr::GlobalStore { .. } | LoweredInstr::BufferStore { .. } => {
                self.execute_store(wave, pc, instruction)?;
            }
            // Every other instruction computes register values or loads from memory.
            LoweredInstr::ScalarLoad { .. }
            | LoweredInstr::BinOp { .. }
            | LoweredInstr::UnaryOp { .. }
            | LoweredInstr::CvtF16F32 { .. }
            | LoweredInstr::TernaryOp { .. }
            | LoweredInstr::Dual { .. }
            | LoweredInstr::Wmma16x16x16F16 { .. }
            | LoweredInstr::GlobalLoad { .. }
            | LoweredInstr::BufferLoad { .. } => self.execute_value(wave, instruction)?,
        }
        self.waves[wave].pc = next;
        Ok(())
    }

    /// Whether `condition` holds for `wave`.
    fn branch_taken(&self, wave: WaveId, condition: BranchCondition) -> Result<bool, EvalError> {
        let registers = &self.waves[wave].registers;
        match condition {
            BranchCondition::Scc1 => registers.read_scc(),
        }
    }

    /// Execute the data effects of an instruction.
    fn execute_value(&mut self, wave: WaveId, instruction: &LoweredInstr) -> Result<(), EvalError> {
        match instruction {
            LoweredInstr::ScalarLoad { .. } => self.execute_scalar(wave, instruction),
            LoweredInstr::Wmma16x16x16F16 {
                dst,
                src_a,
                src_b,
                src_c,
            } => execute_wmma_16x16x16_f16(
                &mut self.arena,
                &mut self.waves[wave].registers,
                *dst,
                *src_a,
                *src_b,
                *src_c,
            ),
            LoweredInstr::BinOp { .. }
            | LoweredInstr::UnaryOp { .. }
            | LoweredInstr::CvtF16F32 { .. }
            | LoweredInstr::TernaryOp { .. }
            | LoweredInstr::Dual { .. }
            | LoweredInstr::GlobalLoad { .. }
            | LoweredInstr::BufferLoad { .. } => {
                for lane in 0..LANES {
                    self.execute_lane(wave, lane, instruction)?;
                }

                // The wave counts a load once, whatever its lanes.
                let load = match instruction {
                    LoweredInstr::GlobalLoad { dst, .. } => dst.regs().to_vec(),
                    LoweredInstr::BufferLoad { dst, .. } => dst.regs().to_vec(),
                    _ => return Ok(()),
                };
                self.waves[wave].load_in_flight.push_back(load);
                Ok(())
            }
            LoweredInstr::MovScalar32 { .. }
            | LoweredInstr::ScalarOp32 { .. }
            | LoweredInstr::ScalarUnary32 { .. }
            | LoweredInstr::ScalarUnaryF32 { .. }
            | LoweredInstr::ScalarMulF32 { .. }
            | LoweredInstr::AddScalar64 { .. }
            | LoweredInstr::ShiftScalar64 { .. }
            | LoweredInstr::ScalarCmp { .. }
            | LoweredInstr::DsStore { .. }
            | LoweredInstr::DsLoad { .. }
            | LoweredInstr::GlobalStore { .. }
            | LoweredInstr::BufferStore { .. }
            | LoweredInstr::BarrierSignal
            | LoweredInstr::BarrierWait
            | LoweredInstr::CondBranch { .. }
            | LoweredInstr::WaitCnt { .. }
            | LoweredInstr::Nop
            | LoweredInstr::DeallocVgprs
            | LoweredInstr::EndPgm => Err(EvalError::UnsupportedInstruction),
        }
    }

    /// Execute one instruction for a lane of `wave` selected by the caller.
    pub(crate) fn execute_lane(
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
            LoweredInstr::UnaryOp { op, dst, src } => {
                let result = evaluate_unary_op(&mut self.arena, registers, lane, *op, *src)?;
                registers.write_vgpr(lane, *dst, result)
            }
            LoweredInstr::CvtF16F32 { dst, half, src } => {
                // The conversion is taken exactly, as floats are exact reals in Revolta.
                let value = registers.read_f32(&mut self.arena, lane, *src)?;
                registers.write_f16_half(&mut self.arena, lane, *dst, *half, value)
            }
            LoweredInstr::TernaryOp { op, dst, srcs } => {
                let result = evaluate_ternary_op(&mut self.arena, registers, lane, *op, *srcs)?;
                registers.write_vgpr(lane, *dst, result)
            }
            LoweredInstr::Dual { halves } => {
                let [first, second] =
                    halves.map(|half| evaluate_dual_half(&mut self.arena, registers, lane, half));
                let ((dst0, value0), (dst1, value1)) = (first?, second?);

                registers.write_vgpr(lane, dst0, value0)?;
                registers.write_vgpr(lane, dst1, value1)
            }
            LoweredInstr::GlobalLoad { dst, address } => {
                registers.global_load(&mut self.arena, &self.global, lane, dst.regs(), *address)
            }
            LoweredInstr::BufferLoad { dst, address } => {
                self.buffer_load(wave, lane, *address, dst.regs())
            }
            _ => Err(EvalError::UnsupportedInstruction),
        }
    }

    /// The event graph and output elements, together with the arena holding their expressions.
    pub(crate) fn finish(self, terminal: revolta_graph::Terminal) -> (EventGraph, FullOutputs) {
        (
            self.graph.finish(terminal),
            self.global.into_outputs(self.arena),
        )
    }

    /// `s_wait_loadcnt outstanding`: every vector load but the last `outstanding` completes, in
    /// issue order.
    pub(super) fn wait_load(&mut self, wave: WaveId, outstanding: usize) {
        let state = &mut self.waves[wave];
        let completed = state.load_in_flight.len().saturating_sub(outstanding);
        for dst in state.load_in_flight.drain(..completed) {
            state.registers.finish_vector_load(&dst);
        }
    }

    /// `s_wait_dscnt outstanding` at the wave's pc: every DS instruction but the last
    /// `outstanding` completes, in issue order.
    pub(super) fn wait_ds(&mut self, wave: WaveId, outstanding: usize) {
        let state = &mut self.waves[wave];
        let pc = state.pc;
        let completed = state.ds_in_flight.len().saturating_sub(outstanding);
        let mut ops = Vec::new();
        for instruction in state.ds_in_flight.drain(..completed) {
            state.registers.finish_vector_load(&instruction.dst);
            ops.push(instruction.op);
        }
        self.record_ds_wait(wave, pc, outstanding, &ops);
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
    use crate::eval::{ArrayKind, BarrierMisuse, Element};
    use crate::frontend::parse::parse_kernel;
    use crate::ir::{Sgpr, Vgpr};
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

    /// The copy kernel's arguments: the addresses of `in`, 0x2000, and of `out`, 0x3000.
    const KERNARG: [u8; 16] = [0, 0x20, 0, 0, 0, 0, 0, 0, 0, 0x30, 0, 0, 0, 0, 0, 0];

    fn arrays(len: u64) -> [ArrayDef; 2] {
        let array = |name: &str, base, kind| ArrayDef {
            name: name.into(),
            base,
            len,
            kind,
            element: Element::Word,
        };
        [
            array("in", 0x2000, ArrayKind::Input),
            array("out", 0x3000, ArrayKind::Output),
        ]
    }

    /// `arrays` of f16 elements.
    fn f16_arrays(len: u64) -> [ArrayDef; 2] {
        arrays(len).map(|array| ArrayDef {
            element: Element::F16,
            ..array
        })
    }

    fn lower(source: &str) -> LoweredKernel {
        lower_kernel(&parse_kernel(source, "copy").unwrap()).unwrap()
    }

    fn interpreter(kernel: &LoweredKernel, arrays: &[ArrayDef]) -> Interpreter<'static> {
        let provenance = crate::analysis::provenance(kernel, &LAUNCH);
        Interpreter::new(kernel, &LAUNCH, &KERNARG, arrays, provenance).unwrap()
    }

    /// Execute the instructions at `steps` in the second wave.
    fn run(
        interp: &mut Interpreter,
        kernel: &LoweredKernel,
        steps: &[usize],
    ) -> Result<(), EvalError> {
        let instructions = kernel.instructions.as_slice();
        steps
            .iter()
            .try_for_each(|&step| match &instructions[step] {
                wait @ LoweredInstr::WaitCnt { .. } => interp.execute_scalar(WAVE, wait),
                store @ LoweredInstr::GlobalStore { .. } => {
                    interp.execute_store(WAVE, InstrId(step as u32), store)
                }
                instruction => interp.execute_value(WAVE, instruction),
            })
    }

    /// `reg` in `lane` of the second wave: its printed value, or why it cannot be read.
    fn vgpr(interp: &Interpreter, lane: usize, reg: u8) -> Result<String, EvalError> {
        let value = interp.waves[WAVE].registers.read_vgpr(lane, Vgpr(reg))?;
        Ok(interp.arena.display_expr(value))
    }

    /// Run the kernel on arrays of `len` elements: how it ended, and the elements of `out`.
    fn run_kernel(source: &str, len: u64) -> (Terminal, Vec<(u64, String)>) {
        run_on(source, &arrays(len))
    }

    /// Run the kernel on `arrays`: how it ended, and the elements of the first output.
    fn run_on(source: &str, arrays: &[ArrayDef]) -> (Terminal, Vec<(u64, String)>) {
        let kernel = lower(source);
        let mut interp = interpreter(&kernel, arrays);
        let terminal = interp.run(&kernel);

        let outputs = interp.global.outputs(&interp.arena);
        let elements = outputs[0].1.iter();
        let printed = elements.map(|&(index, value)| (index, interp.arena.display_expr(value)));
        (terminal, printed.collect())
    }

    #[test]
    fn runs_the_copy_kernel_to_its_end() {
        let (terminal, elements) = run_kernel(COPY, 64);
        let expected: Vec<_> = (0..64).map(|i| (i, format!("in[{i}]"))).collect();

        assert_eq!(terminal, Terminal::Completed);
        assert_eq!(elements, expected);
    }

    #[test]
    fn both_halves_of_a_dual_instruction_read_before_either_writes() {
        let lines = [
            "v_mov_b32_e32 v10, 100",
            "v_dual_mov_b32 v10, 5 :: v_dual_lshlrev_b32 v11, 2, v10",
            "v_mov_b32_e32 v20, 0x111",
            "v_mov_b32_e32 v21, 0x222",
            "v_dual_mov_b32 v20, v21 :: v_dual_mov_b32 v21, v20",
        ];
        let kernel = lower(&COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", &lines.join("\n\t")));
        let mut interp = interpreter(&kernel, &[]);

        run(&mut interp, &kernel, &[1, 2, 3, 4, 5]).unwrap();
        let value = |reg| {
            let word = interp.waves[WAVE].registers.read_vgpr(0, Vgpr(reg));
            interp.arena.as_int_const(word.unwrap())
        };

        // The shift read the 100 that the move replaced; the two moves swapped their registers.
        assert_eq!([value(10), value(11)], [Some(5), Some(400)]);
        assert_eq!([value(20), value(21)], [Some(0x222), Some(0x111)]);
    }

    #[test]
    fn copies_an_f16_array_two_elements_to_a_word() {
        let f16 = f16_arrays(128);
        let (terminal, elements) = run_on(COPY, &f16);
        let expected: Vec<_> = (0..128).map(|i| (i, format!("in[{i}]"))).collect();

        assert_eq!(terminal, Terminal::Completed);
        assert_eq!(elements, expected);

        // An instruction that reads a whole word does not read two halves.
        let store = "global_store_b32 v0, v1, s[2:3]";
        let whole = COPY.replace(store, "v_or_b32_e32 v1, v1, v1");
        let halves = EvalError::F16Halves {
            lane: 0,
            reg: Vgpr(1),
        };
        let aborted = Terminal::Aborted {
            wave: WaveId(0),
            pc: InstrId(5),
            error: halves,
        };
        assert_eq!(run_on(&whole, &f16).0, aborted);
    }

    #[test]
    fn a_conversion_to_f16_writes_one_half_of_its_register() {
        // Work-item i reads the f32 `in[i]` and stores a word of two f16 elements.
        let ([input, _], [_, output]) = (arrays(64), f16_arrays(128));
        let arrays = [input, output];
        let run = |lines: &[&str]| {
            let store = "global_store_b32 v0, v1, s[2:3]";
            let lines = [lines, &[store]].concat().join("\n\t");
            run_on(&COPY.replace(store, &lines), &arrays).1
        };
        let stored = |low: &dyn Fn(u64) -> String, high: &dyn Fn(u64) -> String| -> Vec<_> {
            (0..64)
                .flat_map(|i| [(2 * i, low(i)), (2 * i + 1, high(i))])
                .collect()
        };
        let element = |i: u64| format!("in[{i}]");
        let copy = "v_mov_b32_e32 v2, v1";
        let (low, high) = ("v_cvt_f16_f32_e32 v1.l, v1", "v_cvt_f16_f32_e32 v1.h, v2");

        assert_eq!(run(&[copy, low, high]), stored(&element, &element));
        // The high half of an f32 whose low half was converted has unknown bits.
        assert_eq!(run(&[low]), stored(&element, &|_| "undefined".into()));
        // The low half of the word 0x3c004000 is the f16 2.
        let word = "v_mov_b32_e32 v1, 0x3c004000";
        assert_eq!(run(&[copy, word, high]), stored(&|_| "2".into(), &element));
    }

    /// The copy kernel with a buffer resource over the first `records` bytes of `in` in
    /// s[4:7], and `load` in place of its global load.
    fn with_buffer(high: &str, records: u32, flags: u32, load: &str) -> String {
        let lines = [
            "s_mov_b32 s4, s0",
            high,
            &format!("s_mov_b32 s6, {records}"),
            &format!("s_mov_b32 s7, {flags:#x}"),
            load,
        ];
        COPY.replace("global_load_b32 v1, v0, s[0:1]", &lines.join("\n\t"))
    }

    const BASE_HIGH: &str = "s_and_b32 s5, s1, 0xffff";

    #[test]
    fn a_128_bit_buffer_load_reads_four_words() {
        // Work-item i reads the sixteen bytes at 16i of an f16 array and stores one of its four
        // words, a pair of elements, at the same offset.
        let run = |records: u32, load: &str, stored: u32| {
            let store = format!("global_store_b32 v0, v{stored},");
            let source = with_buffer(BASE_HIGH, records, 0x3102_7000, load)
                .replace("v_lshlrev_b32_e32 v0, 2, v0", "v_lshlrev_b32_e32 v0, 4, v0")
                .replace("global_store_b32 v0, v1,", &store);
            run_on(&source, &f16_arrays(520))
        };
        // The pair work-item i stores, `first` elements into its sixteen bytes, and zeros from
        // work-item `inside` on.
        let pairs = |first: u64, inside: u64| -> Vec<_> {
            let pair = |i: u64| {
                [0, 1].map(|half| {
                    let element = format!("in[{}]", 8 * i + first + half);
                    (8 * i + half, if i < inside { element } else { "0".into() })
                })
            };
            (0..64).flat_map(pair).collect()
        };
        let load = "buffer_load_b128 v[1:4], v0, s[4:7], null offen";

        for register in 1..=4 {
            let first = 2 * (u64::from(register) - 1);
            let stored = run(1040, load, register);
            assert_eq!(stored, (Terminal::Completed, pairs(first, 64)));
        }
        // An immediate offset of sixteen bytes moves the access by eight elements.
        let moved = run(1040, &format!("{load} offset:16"), 1);
        assert_eq!(moved, (Terminal::Completed, pairs(8, 64)));

        // The buffer ends behind the words of the first 32 work-items: the others read zero.
        assert_eq!(run(512, load, 1), (Terminal::Completed, pairs(0, 32)));
        // Each word is checked by itself: a buffer of 520 bytes holds two of the four words of
        // work-item 32.
        assert_eq!(run(520, load, 2), (Terminal::Completed, pairs(2, 33)));
        assert_eq!(run(520, load, 3), (Terminal::Completed, pairs(4, 32)));
    }

    #[test]
    fn a_128_bit_buffer_store_writes_four_words() {
        // Work-item i copies the sixteen bytes at 16i of an f16 array through a buffer over the
        // first `records` bytes of `out`.
        let run = |records: u32, store: &str| {
            let lines = [
                "s_mov_b32 s8, s2",
                "s_and_b32 s9, s3, 0xffff",
                &format!("s_mov_b32 s10, {records}"),
                "s_mov_b32 s11, 0x31027000",
                store,
            ];
            let load = "buffer_load_b128 v[1:4], v0, s[4:7], null offen";
            let source = with_buffer(BASE_HIGH, 1024, 0x3102_7000, load)
                .replace("v_lshlrev_b32_e32 v0, 2, v0", "v_lshlrev_b32_e32 v0, 4, v0")
                .replace("global_store_b32 v0, v1, s[2:3]", &lines.join("\n\t"));
            run_on(&source, &f16_arrays(520))
        };
        // The first `count` elements of `in`, `moved` elements up.
        let copied = |count: u64, moved: u64| -> Vec<_> {
            let element = |i| (i + moved, format!("in[{i}]"));
            (0..count).map(element).collect()
        };
        let store = "buffer_store_b128 v[1:4], v0, s[8:11], null offen";

        assert_eq!(run(1024, store), (Terminal::Completed, copied(512, 0)));
        // An immediate offset of sixteen bytes moves the access by eight elements.
        let moved = run(1040, &format!("{store} offset:16"));
        assert_eq!(moved, (Terminal::Completed, copied(512, 8)));

        // The buffer ends behind the words of the first 32 work-items: the others store nothing.
        assert_eq!(run(512, store), (Terminal::Completed, copied(256, 0)));
        // Each word is checked by itself: a buffer of 520 bytes holds two of the four words of
        // work-item 32.
        assert_eq!(run(520, store), (Terminal::Completed, copied(260, 0)));

        // The buffer does not guard the output: a word inside it and behind `out` is an error.
        let behind = Terminal::Aborted {
            wave: WaveId(1),
            pc: InstrId(13),
            error: EvalError::GlobalWrite { address: 0x3410 },
        };
        assert_eq!(run(2048, &format!("{store} offset:32")).0, behind);
    }

    #[test]
    fn rejects_a_buffer_resource_it_does_not_model() {
        let load = "buffer_load_b128 v[1:4], v0, s[4:7], null offen";
        let rejected = |high: &str, flags: u32, reason| {
            let aborted = Terminal::Aborted {
                wave: WaveId(0),
                pc: InstrId(7),
                error: EvalError::UnsupportedBufferResource { reason },
            };
            assert_eq!(
                run_kernel(&with_buffer(high, 128, flags, load), 64).0,
                aborted
            );
        };

        rejected("s_mov_b32 s5, 0x40000000", 0x3002_0000, "swizzling enabled");
        rejected(BASE_HIGH, 0x3082_0000, "ADD_TID_ENABLE set");
        // gfx950's raw-buffer flags select the structured check, which reads zero here.
        rejected(BASE_HIGH, 0x0002_0000, "OOB_SELECT is not 3");
        rejected(BASE_HIGH, 0x3000_0000, "FORMAT is 0");
    }

    #[test]
    fn a_hint_or_a_hazard_wait_changes_no_output() {
        let load = "global_load_b32 v1, v0, s[0:1]";
        let hints = [
            "s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)",
            "s_wait_alu depctr_sa_sdst(0)",
            "s_clause 0x0",
            "s_nop 0",
        ];
        for hint in hints {
            let hinted = COPY.replace(load, &format!("{hint}\n\t{load}"));
            assert_eq!(run_kernel(&hinted, 64), run_kernel(COPY, 64), "{hint}");
        }
    }

    #[test]
    fn a_wave_that_deallocated_its_vgprs_may_only_end() {
        let message = "s_sendmsg sendmsg(MSG_DEALLOC_VGPRS)";
        // The GEMM's end: the message between the last store and `s_endpgm`.
        let ended = COPY.replace("s_endpgm", &format!("{message}\n\ts_endpgm"));
        assert_eq!(run_kernel(&ended, 64), run_kernel(COPY, 64));

        let store = "global_store_b32 v0, v1, s[2:3]";
        let early = COPY.replace(store, &format!("{message}\n\t{store}"));
        let aborted = Terminal::Aborted {
            wave: WaveId(0),
            pc: InstrId(5),
            error: EvalError::RunsOnAfterDeallocVgprs,
        };
        assert_eq!(run_kernel(&early, 64).0, aborted);
    }

    #[test]
    fn stops_at_the_instruction_a_wave_cannot_execute() {
        let without = |instruction: &str| COPY.replace(instruction, "");
        let aborted = |source: &str, len, wave, pc, error| {
            let expected = Terminal::Aborted {
                wave: WaveId(wave),
                pc: InstrId(pc),
                error,
            };
            assert_eq!(run_kernel(source, len).0, expected);
        };

        // Without its wait, the store reads the load's pending destination.
        let pending = EvalError::PendingVgpr {
            lane: 0,
            reg: Vgpr(1),
        };
        aborted(&without("s_wait_loadcnt 0x0"), 64, 0, 4, pending);

        // Without its wait, the global load takes its address from the scalar load's pending
        // destination.
        let pending = EvalError::PendingSgpr(Sgpr(0));
        aborted(&without("s_wait_kmcnt 0x0"), 64, 0, 2, pending);

        // The second wave reads past arrays of 32 elements.
        let outside = EvalError::GlobalRead { address: 0x2080 };
        aborted(COPY, 32, 1, 3, outside);

        aborted(&without("s_endpgm"), 64, 0, 6, EvalError::MissingEndPgm);
    }

    #[test]
    fn a_backward_branch_repeats_a_loop_while_scc_is_set() {
        let lines = [
            "s_mov_b32 s4, 0",
            ".Lloop:",
            "v_lshlrev_b32_e32 v0, 1, v0",
            "s_add_co_i32 s4, s4, 1",
            "s_cmp_lg_u32 s4, 2",
            "s_cbranch_scc1 .Lloop",
        ];
        let looped = COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", &lines.join("\n\t"));

        // Two rounds shift each lane's index by the two bits of the copy kernel's shift.
        assert_eq!(run_kernel(&looped, 64), run_kernel(COPY, 64));

        // No instruction wrote the SCC this branch reads.
        let unwritten = COPY.replace("s_endpgm", ".Lend:\n\ts_cbranch_scc1 .Lend\n\ts_endpgm");
        let aborted = Terminal::Aborted {
            wave: WaveId(0),
            pc: InstrId(6),
            error: EvalError::UninitializedScc,
        };
        assert_eq!(run_kernel(&unwritten, 64).0, aborted);
    }

    #[test]
    fn the_shift_turns_each_work_item_id_into_a_byte_offset() {
        let kernel = lower(COPY);
        let mut interp = interpreter(&kernel, &[]);

        run(&mut interp, &kernel, &[1]).unwrap();
        let offset = |lane| {
            let value = interp.waves[WAVE].registers.read_vgpr(lane, Vgpr(0));
            interp.arena.as_int_const(value.unwrap())
        };

        assert_eq!([offset(0), offset(31)], [Some(128), Some(252)]);
    }

    #[test]
    fn copies_each_input_element_to_the_output() {
        let kernel = lower(COPY);
        let mut interp = interpreter(&kernel, &arrays(64));

        // Up to the load, whose destination v1 is pending.
        run(&mut interp, &kernel, &[0, 1, 2, 3]).unwrap();
        let pending = EvalError::PendingVgpr {
            lane: 0,
            reg: Vgpr(1),
        };
        assert_eq!(vgpr(&interp, 0, 1), Err(pending));

        // The wait, then the store.
        run(&mut interp, &kernel, &[4, 5]).unwrap();
        assert_eq!(vgpr(&interp, 0, 1).unwrap(), "in[32]");

        let outputs = interp.global.outputs(&interp.arena);
        let [(name, elements)] = outputs.as_slice() else {
            panic!("expected one output array, found {outputs:?}");
        };
        let element = |i: usize| (elements[i].0, interp.arena.display_expr(elements[i].1));
        assert_eq!((name.as_str(), elements.len()), ("out", 32));
        assert_eq!(element(0), (32, "in[32]".to_owned()));
        assert_eq!(element(31), (63, "in[63]".to_owned()));
    }

    #[test]
    fn a_partial_wait_completes_the_oldest_loads() {
        let load = "global_load_b32 v1, v0, s[0:1]";
        let two_loads = COPY
            .replace(
                load,
                "global_load_b32 v1, v0, s[0:1]\n\tglobal_load_b32 v2, v0, s[0:1]",
            )
            .replace("s_wait_loadcnt 0x0", "s_wait_loadcnt 0x1");
        let kernel = lower(&two_loads);
        let mut interp = interpreter(&kernel, &arrays(64));

        run(&mut interp, &kernel, &[0, 1, 2, 3, 4, 5]).unwrap();
        let pending = EvalError::PendingVgpr {
            lane: 31,
            reg: Vgpr(2),
        };

        assert_eq!(vgpr(&interp, 31, 1).unwrap(), "in[63]");
        assert_eq!(vgpr(&interp, 31, 2), Err(pending));
    }

    /// How the copy kernel ends with `lines` in front of its `s_endpgm`.
    fn end_with(lines: &[&str]) -> Terminal {
        let lines = [lines, &["s_endpgm"]].concat();
        run_kernel(&COPY.replace("s_endpgm", &lines.join("\n\t")), 64).0
    }

    #[test]
    fn rejects_a_wave_that_does_not_signal_once_and_then_wait() {
        let (signal, wait) = ("s_barrier_signal -1", "s_barrier_wait -1");
        let aborted = |wave, pc, misuse| Terminal::Aborted {
            wave: WaveId(wave),
            pc: InstrId(pc),
            error: EvalError::BarrierMisuse(misuse),
        };

        assert_eq!(end_with(&[signal, wait, signal, wait]), Terminal::Completed);
        let twice = aborted(0, 7, BarrierMisuse::SignalTwice);
        assert_eq!(end_with(&[signal, signal, wait]), twice);
        let unsignaled = aborted(0, 6, BarrierMisuse::WaitWithoutSignal);
        assert_eq!(end_with(&[wait]), unsignaled);
        // The second wave passes its first wait once both signaled.
        let again = aborted(1, 8, BarrierMisuse::WaitWithoutSignal);
        assert_eq!(end_with(&[signal, wait, wait]), again);
        let exits = aborted(0, 7, BarrierMisuse::SignalThenExit);
        assert_eq!(end_with(&[signal]), exits);
    }

    #[test]
    fn a_wave_may_exit_instead_of_signaling() {
        // Only the second wave leaves, the one whose index in the workgroup is not 0.
        let lines = [
            "s_bfe_u32 s4, ttmp8, 0x50019",
            "s_cmp_lg_u32 s4, 0",
            "s_cbranch_scc1 .Lend",
            "s_barrier_signal -1",
            "s_barrier_wait -1",
            ".Lend:",
        ];

        assert_eq!(end_with(&lines), Terminal::Completed);
    }

    #[test]
    fn rejects_loads_and_stores_it_cannot_execute() {
        let kernel = lower(COPY);
        let outcome = |len, steps: &[usize]| {
            let mut interp = interpreter(&kernel, &arrays(len));
            run(&mut interp, &kernel, steps)
        };

        // Without the wait, the store reads the load's pending destination.
        let pending = EvalError::PendingVgpr {
            lane: 0,
            reg: Vgpr(1),
        };
        assert_eq!(outcome(64, &[0, 1, 2, 3, 5]), Err(pending));

        // The second wave reads past arrays of 32 elements.
        let outside = EvalError::GlobalRead { address: 0x2080 };
        assert_eq!(outcome(32, &[0, 1, 2, 3]), Err(outside));

        // Without the shift, a work-item ID is no element's offset.
        let unaligned = EvalError::GlobalRead { address: 0x2021 };
        assert_eq!(outcome(64, &[0, 2, 3]), Err(unaligned));
    }

    #[test]
    fn rejects_lanes_racing_for_a_byte_of_a_store() {
        let shift = "v_lshlrev_b32_e32 v0, 2, v0";
        let race = |pc, address| Terminal::Aborted {
            wave: WaveId(0),
            pc: InstrId(pc),
            error: EvalError::GlobalRace {
                address,
                lanes: [0, 1],
            },
        };

        // Every lane stores the word at offset 0.
        let same = COPY.replace(shift, "v_mov_b32_e32 v0, 0");
        assert_eq!(run_kernel(&same, 64).0, race(5, 0x3000));

        // Two bytes apart in an f16 array, lane 1's word starts on the high half of lane 0's.
        let halves = COPY.replace(shift, "v_lshlrev_b32_e32 v0, 1, v0");
        assert_eq!(run_on(&halves, &f16_arrays(128)).0, race(5, 0x3002));

        // In descending order lane 1's word ends on the low half of lane 0's, at 2 * 63.
        let descending = "v_xor_b32_e32 v0, 63, v0\n\tv_lshlrev_b32_e32 v0, 1, v0";
        let halves = COPY.replace(shift, descending);
        assert_eq!(run_on(&halves, &f16_arrays(128)).0, race(6, 0x307e));
    }
}
