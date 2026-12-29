//! The interpreter of one selected workgroup.

use id_collections::IdVec;
use revolta_expr::FullOutputs;
use revolta_expr::symbolic_full::{ExprArena, ExprId, Type, Width};
use revolta_graph::{EventGraph, GraphBuilder, Provenance};

use crate::ir::{
    BranchCondition, BufferLoadDst, BufferStoreSrc, CarryOp, InstrId, LaneMask, LoweredInstr,
    LoweredKernel, Vgpr, Vop3Src,
};

use super::EvalError;
use super::arithm::{
    evaluate_bin_op, evaluate_cmp, evaluate_cmp_e64, evaluate_cmp64, evaluate_cndmask,
    evaluate_cndmask_e64, evaluate_dual_half, evaluate_fmac, evaluate_ldexp_f32,
    evaluate_ternary_op, evaluate_unary_op,
};
use super::barrier::Barrier;
use super::declarations::declare_orders;
use super::global::{ArrayDef, GlobalMemory};
use super::launch::{WorkgroupLaunch, initialize_waves};
use super::lds::Lds;
use super::record::BarrierRecord;
use super::scalar::KernargBuffer;
use super::wave::{LANES, Status, WaveId, WaveRegisters, WaveState, concrete_word};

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
            // RDNA 4 gives a workgroup up to 64 KiB of LDS.
            .filter(|&size| size <= 64 * 1024)
            .ok_or_else(|| EvalError::Launch {
                message: "expected .amdhsa_group_segment_fixed_size of at most 64 KiB".into(),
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

    /// Run each ready wave until it exits; stop at the first instruction a wave cannot execute.
    /// `kernel` must be the kernel `new` launched.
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
                // The AMD frontend completes a wave's DS instructions at `s_endpgm`, with a TODO
                // to confirm it in the ISA; the same holds here.
                self.wait_ds(wave, 0);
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
            LoweredInstr::MovScalar32 { .. }
            | LoweredInstr::MovScalar64 { .. }
            | LoweredInstr::ScalarOp32 { .. }
            | LoweredInstr::ScalarOp64 { .. }
            | LoweredInstr::ShiftScalar64 { .. }
            | LoweredInstr::ScalarCmp { .. }
            | LoweredInstr::ScalarCmp64 { .. }
            | LoweredInstr::BitCmpScalar64 { .. }
            | LoweredInstr::ReadFirstLane { .. }
            | LoweredInstr::GlobalInv
            | LoweredInstr::WaitCnt { .. }
            | LoweredInstr::Clause
            | LoweredInstr::DelayAlu
            | LoweredInstr::WaitAlu
            | LoweredInstr::Nop => self.execute_scalar(wave, instruction)?,
            LoweredInstr::DsStore { .. }
            | LoweredInstr::DsLoad { .. }
            | LoweredInstr::DsBPermute { .. } => {
                self.execute_ds(wave, pc, instruction)?;
            }
            // Every other instruction computes register values or accesses global memory.
            LoweredInstr::ScalarLoad { .. }
            | LoweredInstr::BinOp { .. }
            | LoweredInstr::UnaryOp { .. }
            | LoweredInstr::TernaryOp { .. }
            | LoweredInstr::LdexpF32 { .. }
            | LoweredInstr::Cmp { .. }
            | LoweredInstr::CmpE64 { .. }
            | LoweredInstr::Cmp64 { .. }
            | LoweredInstr::CndMask32 { .. }
            | LoweredInstr::CndMask32E64 { .. }
            | LoweredInstr::CarryOp32 { .. }
            | LoweredInstr::FmaF32 { .. }
            | LoweredInstr::FmacF32 { .. }
            | LoweredInstr::Dual { .. }
            | LoweredInstr::GlobalLoad { .. }
            | LoweredInstr::GlobalStore { .. }
            | LoweredInstr::BufferLoad { .. }
            | LoweredInstr::BufferStore { .. } => self.execute_value(wave, instruction)?,
        }
        self.waves[wave].pc = next;
        Ok(())
    }

    /// Whether `condition` holds for `wave`.
    fn branch_taken(&self, wave: WaveId, condition: BranchCondition) -> Result<bool, EvalError> {
        let registers = &self.waves[wave].registers;
        match condition {
            BranchCondition::Scc0 => Ok(!registers.read_scc()?),
            BranchCondition::Scc1 => registers.read_scc(),
            BranchCondition::VccNz => Ok(registers.read_vcc_mask(&self.arena)? != 0),
            BranchCondition::VccZ => Ok(registers.read_vcc_mask(&self.arena)? == 0),
            BranchCondition::ExecZ => Ok(self.waves[wave].exec == 0),
            BranchCondition::ExecNz => Ok(self.waves[wave].exec != 0),
        }
    }

    /// Execute the data effects of an instruction.
    fn execute_value(&mut self, wave: WaveId, instruction: &LoweredInstr) -> Result<(), EvalError> {
        match instruction {
            LoweredInstr::ScalarLoad { .. } => self.execute_scalar(wave, instruction),
            LoweredInstr::Cmp { op, src0, src1 } => {
                self.write_comparison(wave, LaneMask::Vcc, |arena, registers, lane| {
                    evaluate_cmp(arena, registers, lane, *op, *src0, *src1)
                })
            }
            LoweredInstr::CmpE64 {
                op,
                dst,
                src0,
                src1,
            } => self.write_comparison(wave, *dst, |arena, registers, lane| {
                evaluate_cmp_e64(arena, registers, lane, *op, *src0, *src1)
            }),
            LoweredInstr::Cmp64 {
                op,
                signedness,
                dst,
                src0,
                src1,
            } => self.write_comparison(wave, *dst, |arena, registers, lane| {
                evaluate_cmp64(arena, registers, lane, *op, *signedness, *src0, *src1)
            }),
            LoweredInstr::CarryOp32 {
                op,
                dst,
                carry_out,
                src0,
                src1,
                carry_in,
            } => self.execute_carry_op(wave, *op, *dst, *carry_out, *src0, *src1, *carry_in),
            LoweredInstr::BinOp { .. }
            | LoweredInstr::UnaryOp { .. }
            | LoweredInstr::TernaryOp { .. }
            | LoweredInstr::LdexpF32 { .. }
            | LoweredInstr::CndMask32 { .. }
            | LoweredInstr::CndMask32E64 { .. }
            | LoweredInstr::FmaF32 { .. }
            | LoweredInstr::FmacF32 { .. }
            | LoweredInstr::Dual { .. }
            | LoweredInstr::GlobalLoad { .. }
            | LoweredInstr::GlobalStore { .. }
            | LoweredInstr::BufferLoad { .. }
            | LoweredInstr::BufferStore { .. } => {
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
            | LoweredInstr::MovScalar64 { .. }
            | LoweredInstr::ScalarOp32 { .. }
            | LoweredInstr::ScalarOp64 { .. }
            | LoweredInstr::ShiftScalar64 { .. }
            | LoweredInstr::ScalarCmp { .. }
            | LoweredInstr::ScalarCmp64 { .. }
            | LoweredInstr::BitCmpScalar64 { .. }
            | LoweredInstr::ReadFirstLane { .. }
            | LoweredInstr::GlobalInv
            | LoweredInstr::DsStore { .. }
            | LoweredInstr::DsLoad { .. }
            | LoweredInstr::DsBPermute { .. }
            | LoweredInstr::BarrierSignal
            | LoweredInstr::BarrierWait
            | LoweredInstr::CondBranch { .. }
            | LoweredInstr::WaitCnt { .. }
            | LoweredInstr::Clause
            | LoweredInstr::DelayAlu
            | LoweredInstr::WaitAlu
            | LoweredInstr::Nop
            | LoweredInstr::EndPgm => Err(EvalError::UnsupportedInstruction),
        }
    }

    /// Evaluate a comparison in every lane before writing `dst`, which may overlap a source.
    fn write_comparison(
        &mut self,
        wave: WaveId,
        dst: LaneMask,
        evaluate: impl Fn(&mut ExprArena, &WaveRegisters, usize) -> Result<ExprId, EvalError>,
    ) -> Result<(), EvalError> {
        let registers = &mut self.waves[wave].registers;
        let conditions = (0..LANES)
            .map(|lane| evaluate(&mut self.arena, registers, lane))
            .collect::<Result<Vec<_>, _>>()?;
        registers.write_lane_mask(&mut self.arena, dst, &conditions)
    }

    /// Every lane's sources and carry in are read before `dst` or `carry_out` is written, since
    /// either may overlap a source.
    #[allow(clippy::too_many_arguments)]
    fn execute_carry_op(
        &mut self,
        wave: WaveId,
        op: CarryOp,
        dst: Vgpr,
        carry_out: Option<LaneMask>,
        src0: Vop3Src,
        src1: Vop3Src,
        carry_in: Option<LaneMask>,
    ) -> Result<(), EvalError> {
        let registers = &mut self.waves[wave].registers;
        let mut results = Vec::with_capacity(LANES);
        for lane in 0..LANES {
            let a = registers.read_src(&mut self.arena, lane, src0)?;
            let b = registers.read_src(&mut self.arena, lane, src1)?;
            let word =
                |value| concrete_word(&self.arena, value).ok_or(EvalError::SymbolicWord { lane });
            let (a, b) = (word(a)?, word(b)?);
            let carry = match carry_in {
                Some(mask) => {
                    let condition = registers.read_lane_condition(&mut self.arena, lane, mask)?;
                    self.arena
                        .as_bool(condition)
                        .ok_or(EvalError::SymbolicWord { lane })?
                }
                None => false,
            };
            results.push(op.apply(a, b, carry));
        }
        let mut carries = Vec::with_capacity(LANES);
        for (lane, &(value, carry)) in results.iter().enumerate() {
            let value = self.arena.int(i64::from(value));
            registers.write_vgpr(lane, dst, value)?;
            carries.push(self.arena.bool_val(carry));
        }
        match carry_out {
            Some(mask) => registers.write_lane_mask(&mut self.arena, mask, &carries),
            None => Ok(()),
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
            LoweredInstr::TernaryOp { op, dst, srcs } => {
                let result = evaluate_ternary_op(&mut self.arena, registers, lane, *op, *srcs)?;
                registers.write_vgpr(lane, *dst, result)
            }
            LoweredInstr::LdexpF32 { dst, src0, src1 } => {
                let result = evaluate_ldexp_f32(&mut self.arena, registers, lane, *src0, *src1)?;
                registers.write_vgpr(lane, *dst, result)
            }
            LoweredInstr::CndMask32 { dst, src0, src1 } => {
                let result = evaluate_cndmask(&mut self.arena, registers, lane, *src0, *src1)?;
                registers.write_vgpr(lane, *dst, result)
            }
            LoweredInstr::CndMask32E64 {
                dst,
                src0,
                src1,
                mask,
            } => {
                let result =
                    evaluate_cndmask_e64(&mut self.arena, registers, lane, *src0, *src1, *mask)?;
                registers.write_vgpr(lane, *dst, result)
            }
            LoweredInstr::FmaF32 {
                dst,
                src0,
                src1,
                src2,
            } => {
                let a = registers.read_f32_src(&mut self.arena, lane, *src0)?;
                let b = registers.read_f32_src(&mut self.arena, lane, *src1)?;
                let c = registers.read_f32_src(&mut self.arena, lane, *src2)?;
                let result = self.arena.fma(Type::Float(Width(32)), a, b, c);
                registers.write_vgpr(lane, *dst, result)
            }
            LoweredInstr::FmacF32 { dst, src0, src1 } => {
                let result = evaluate_fmac(&mut self.arena, registers, lane, *dst, *src0, *src1)?;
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
            LoweredInstr::GlobalStore { src, address } => registers.global_store(
                &mut self.arena,
                &mut self.global,
                lane,
                &src.regs(),
                *address,
            ),
            LoweredInstr::BufferLoad { dst, address } => match dst {
                BufferLoadDst::U16(dst) => self.buffer_load_u16(wave, lane, *address, *dst),
                BufferLoadDst::B32(dst) => self.buffer_load(wave, lane, *address, *dst),
            },
            LoweredInstr::BufferStore { src, address } => match src {
                BufferStoreSrc::B16(src) => self.buffer_store_b16(wave, lane, *address, *src),
            },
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
    use crate::eval::{ArrayKind, BarrierMisuse, Element, OutputType};
    use crate::frontend::parse::parse_kernel;
    use crate::ir::{ScalarLoadDst, Sgpr, Vgpr};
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
            array("out", 0x3000, ArrayKind::Output(OutputType::F32)),
        ]
    }

    /// `arrays` of bf16 elements.
    fn bf16_arrays(len: u64) -> [ArrayDef; 2] {
        arrays(len).map(|array| ArrayDef {
            element: Element::Bf16,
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
                scalar @ (LoweredInstr::WaitCnt { .. } | LoweredInstr::GlobalInv) => {
                    interp.execute_scalar(WAVE, scalar)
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
    fn copies_a_bf16_array_two_elements_to_a_word() {
        let bf16 = bf16_arrays(128);
        let (terminal, elements) = run_on(COPY, &bf16);
        let expected: Vec<_> = (0..128).map(|i| (i, format!("in[{i}]"))).collect();

        assert_eq!(terminal, Terminal::Completed);
        assert_eq!(elements, expected);

        // Neither an instruction that reads a whole word nor a scalar load reads two halves.
        let store = "global_store_b32 v0, v1, s[2:3]";
        let aborted = |line: &str, error| {
            let terminal = Terminal::Aborted {
                wave: WaveId(0),
                pc: InstrId(5),
                error,
            };
            assert_eq!(run_on(&COPY.replace(store, line), &bf16).0, terminal);
        };
        let halves = EvalError::Bf16Halves {
            lane: 0,
            reg: Vgpr(1),
        };
        aborted("v_add_f32_e32 v1, v1, v1", halves);
        let unread = EvalError::GlobalRead { address: 0x2000 };
        aborted("s_load_b32 s4, s[0:1], 0x0", unread);
    }

    #[test]
    fn lds_words_and_lane_exchanges_keep_two_bf16_halves() {
        let bf16 = bf16_arrays(128);
        // The copy kernel with LDS, where `lines` move each loaded word from v1 to v2.
        let moved = |load: &str, lines: &[&str]| {
            let lines = format!("{}\n\tglobal_store_b32 v0, v2, s[2:3]", lines.join("\n\t"));
            COPY.replace(
                ".amdhsa_group_segment_fixed_size 0",
                ".amdhsa_group_segment_fixed_size 256",
            )
            .replace("global_load_b32 v1, v0, s[0:1]", load)
            .replace("global_store_b32 v0, v1, s[2:3]", &lines)
        };
        let own = "global_load_b32 v1, v0, s[0:1]";
        let elements = |index: fn(u64) -> u64| -> Vec<_> {
            (0..128).map(|i| (i, format!("in[{}]", index(i)))).collect()
        };

        // Through each work-item's own LDS word, whose store the event graph records as a pair.
        let through = [
            "ds_store_b32 v0, v1",
            "s_wait_dscnt 0x0",
            "ds_load_b32 v2, v0",
            "s_wait_dscnt 0x0",
        ];
        let stored = moved(own, &through);
        assert_eq!(
            run_on(&stored, &bf16),
            (Terminal::Completed, elements(|i| i))
        );
        let kernel = lower(&stored);
        let mut interp = interpreter(&kernel, &bf16);
        interp.run(&kernel);
        let dump = interp.finish(revolta_graph::Terminal::Completed).0.dump();
        assert!(dump.contains("write ordinary shared by t0 [0x0,+4) = (n"));

        // From the lane beside it.
        let beside = [
            "v_xor_b32_e32 v3, 4, v0",
            "ds_bpermute_b32 v2, v3, v1",
            "s_wait_dscnt 0x0",
        ];
        let exchanged = run_on(&moved(own, &beside), &bf16);
        assert_eq!(exchanged, (Terminal::Completed, elements(|i| i ^ 2)));

        // Every lane stores to the LDS word at 0: the same two halves are one store, others race.
        let shared = [
            "v_mov_b32_e32 v3, 0",
            "ds_store_b32 v3, v1",
            "s_wait_dscnt 0x0",
            "ds_load_b32 v2, v3",
            "s_wait_dscnt 0x0",
        ];
        let first = "v_mov_b32_e32 v3, 0\n\tglobal_load_b32 v1, v3, s[0:1]";
        let uniform = run_on(&moved(first, &shared[1..]), &bf16);
        assert_eq!(uniform, (Terminal::Completed, elements(|i| i % 2)));
        let race = run_on(&moved(own, &shared), &bf16).0;
        assert!(matches!(
            race,
            Terminal::Aborted {
                error: EvalError::LdsRace(_),
                ..
            }
        ));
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
    fn a_carry_out_feeds_the_high_word_of_a_64_bit_sum() {
        // v0 is the work-item id: 32 in lane 0 of the second wave, 40 in lane 8.
        let lines = [
            "v_add_co_u32 v10, s4, 0xffffffd8, v0",
            "v_add_co_ci_u32_e64 v11, null, 5, 0, s4",
            "v_sub_co_u32 v12, vcc_lo, v0, 40",
            "v_subrev_co_ci_u32_e32 v13, vcc_lo, v0, v0, vcc_lo",
        ];
        let kernel = lower(&COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", &lines.join("\n\t")));
        let mut interp = interpreter(&kernel, &[]);

        run(&mut interp, &kernel, &[1, 2, 3, 4]).unwrap();
        let registers = &interp.waves[WAVE].registers;
        let value = |lane, reg| {
            let word = registers.read_vgpr(lane, Vgpr(reg)).unwrap();
            interp.arena.as_int_const(word)
        };

        // The sum carries from lane 8 on; the difference borrows below it.
        let carries = registers.read_sgpr_word(&interp.arena, Sgpr(4));
        assert_eq!(carries, Ok(0xffff_ff00));
        assert_eq!([value(0, 10), value(8, 10)], [Some(0xffff_fff8), Some(0)]);
        assert_eq!([value(0, 11), value(8, 11)], [Some(5), Some(6)]);
        assert_eq!([value(0, 12), value(8, 12)], [Some(0xffff_fff8), Some(0)]);
        assert_eq!([value(0, 13), value(8, 13)], [Some(0xffff_ffff), Some(0)]);
    }

    #[test]
    fn a_carry_operation_needs_concrete_words() {
        let add = "v_add_co_u32 v2, vcc_lo, v1, v0";
        let source = COPY.replace("global_store_b32 v0, v1, s[2:3]", add);

        let aborted = Terminal::Aborted {
            wave: WaveId(0),
            pc: InstrId(5),
            error: EvalError::SymbolicWord { lane: 0 },
        };
        assert_eq!(run_kernel(&source, 64).0, aborted);
    }

    #[test]
    fn an_accumulate_half_reads_what_the_other_half_replaces() {
        let lines = [
            "v_mov_b32_e32 v10, 1.0",
            "v_mov_b32_e32 v13, 0.5",
            "v_dual_mov_b32 v13, 4.0 :: v_dual_fmac_f32 v10, 2.0, v13",
        ];
        let kernel = lower(&COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", &lines.join("\n\t")));
        let mut interp = interpreter(&kernel, &[]);

        run(&mut interp, &kernel, &[1, 2, 3]).unwrap();
        assert_eq!(vgpr(&interp, 0, 10).unwrap(), "fma(2, 0.5, 1)");
    }

    #[test]
    fn multiplies_and_adds_floats_in_one_instruction() {
        let fma = "v_fma_f32 v4, v1, v2, v3";
        let fmac = "v_fmac_f32_e32 v4, 2.0, v1";
        let lines = COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", &format!("{fma}\n\t{fmac}"));
        let kernel = lower(&lines);
        let mut interp = interpreter(&kernel, &[]);

        let name = interp.arena.intern_string("x");
        for reg in [1, 2, 3] {
            let element = interp.arena.input_element(name, u64::from(reg));
            let registers = &mut interp.waves[WAVE].registers;
            registers.write_vgpr(0, Vgpr(reg), element).unwrap();
        }
        let instructions = kernel.instructions.as_slice();

        interp.execute_lane(WAVE, 0, &instructions[1]).unwrap();
        assert_eq!(vgpr(&interp, 0, 4).unwrap(), "fma(x[1], x[2], x[3])");

        interp.execute_lane(WAVE, 0, &instructions[2]).unwrap();
        let accumulated = "fma(2, x[1], fma(x[1], x[2], x[3]))";
        assert_eq!(vgpr(&interp, 0, 4).unwrap(), accumulated);
    }

    #[test]
    fn a_scalar_load_reads_the_elements_of_an_input_array() {
        let kernel = lower(COPY);
        let mut interp = interpreter(&kernel, &arrays(64));
        let pointer = [Sgpr(0), Sgpr(1)];
        let regs = std::array::from_fn(|i| Sgpr(16 + i as u8));
        let wide = LoweredInstr::ScalarLoad {
            dst: ScalarLoadDst::B512(regs),
            base: pointer,
            offset: 16,
        };
        let wait = LoweredInstr::WaitCnt {
            loadcnt: None,
            dscnt: None,
            kmcnt: Some(0),
        };

        // After the kernel's own load and wait, s[0:1] points at `in`.
        run(&mut interp, &kernel, &[0, 2]).unwrap();
        interp.execute_scalar(WAVE, &wide).unwrap();
        interp.execute_scalar(WAVE, &wait).unwrap();
        let element = |reg| {
            let value = interp.waves[WAVE].registers.read_sgpr(reg).unwrap();
            interp.arena.display_expr(value)
        };
        assert_eq!([element(Sgpr(16)), element(Sgpr(31))], ["in[4]", "in[19]"]);

        // `out` holds no input element.
        let from_output = LoweredInstr::ScalarLoad {
            dst: ScalarLoadDst::B32(Sgpr(8)),
            base: [Sgpr(2), Sgpr(3)],
            offset: 0,
        };
        assert_eq!(
            interp.execute_scalar(WAVE, &from_output),
            Err(EvalError::GlobalRead { address: 0x3000 })
        );
    }

    #[test]
    fn a_wide_load_reads_consecutive_elements() {
        let load = "global_load_b32 v1, v0, s[0:1]";
        let loaded = |wide: &str, regs: &[u8]| {
            let kernel = lower(&COPY.replace(load, wide));
            let mut interp = interpreter(&kernel, &arrays(70));
            run(&mut interp, &kernel, &[0, 1, 2, 3, 4]).unwrap();
            regs.iter()
                .map(|&reg| vgpr(&interp, 31, reg).unwrap())
                .collect::<Vec<_>>()
        };

        let three = loaded("global_load_b96 v[7:9], v0, s[0:1] offset:8", &[7, 8, 9]);
        assert_eq!(three, ["in[65]", "in[66]", "in[67]"]);

        let four = loaded("global_load_b128 v[1:4], v0, s[0:1]", &[1, 2, 3, 4]);
        assert_eq!(four, ["in[63]", "in[64]", "in[65]", "in[66]"]);
    }

    #[test]
    fn a_two_word_store_writes_consecutive_elements() {
        let load = "global_load_b32 v1, v0, s[0:1]";
        let store = "global_store_b32 v0, v1, s[2:3]";
        let pair = "v_lshlrev_b32_e32 v0, 1, v0\n\tglobal_store_b64 v0, v[3:4], s[2:3]";
        let source = COPY
            .replace(load, "global_load_b128 v[1:4], v0, s[0:1]")
            .replace(store, pair);

        let (terminal, elements) = run_kernel(&source, 128);
        let stored = |i: u64| [(2 * i, i + 2), (2 * i + 1, i + 3)];
        let expected = (0..64).flat_map(stored);
        let expected: Vec<_> = expected
            .map(|(to, from)| (to, format!("in[{from}]")))
            .collect();
        assert_eq!((terminal, elements), (Terminal::Completed, expected));
    }

    #[test]
    fn a_three_word_store_writes_consecutive_elements() {
        let load = "global_load_b32 v1, v0, s[0:1]";
        let store = "global_store_b32 v0, v1, s[2:3]";
        let three = "v_lshlrev_b32_e32 v0, 2, v0\n\tglobal_store_b96 v0, v[1:3], s[2:3]";
        let source = COPY
            .replace(load, "global_load_b128 v[1:4], v0, s[0:1]")
            .replace(store, three);

        // Each work-item's slot is four elements: the store leaves the fourth unwritten.
        let (terminal, elements) = run_kernel(&source, 256);
        let stored = |i: u64| (0..3).map(move |word| (4 * i + word, i + word));
        let expected: Vec<_> = (0..64)
            .flat_map(stored)
            .map(|(to, from)| (to, format!("in[{from}]")))
            .collect();
        assert_eq!((terminal, elements), (Terminal::Completed, expected));
    }

    #[test]
    fn a_four_word_store_writes_consecutive_elements() {
        let load = "global_load_b32 v1, v0, s[0:1]";
        let store = "global_store_b32 v0, v1, s[2:3]";
        let four = "v_lshlrev_b32_e32 v0, 2, v0\n\tglobal_store_b128 v0, v[1:4], s[2:3]";
        let source = COPY
            .replace(load, "global_load_b128 v[1:4], v0, s[0:1]")
            .replace(store, four);

        let (terminal, elements) = run_kernel(&source, 256);
        let stored = |i: u64| (0..4).map(move |word| (4 * i + word, i + word));
        let expected: Vec<_> = (0..64)
            .flat_map(stored)
            .map(|(to, from)| (to, format!("in[{from}]")))
            .collect();
        assert_eq!((terminal, elements), (Terminal::Completed, expected));
    }

    #[test]
    fn an_address_offset_moves_the_access() {
        let load = "global_load_b32 v1, v0, s[0:1]";
        let shifted = COPY.replace(load, "global_load_b32 v1, v0, s[0:1] offset:4");

        let (terminal, elements) = run_kernel(&shifted, 65);
        let expected: Vec<_> = (0..64).map(|i| (i, format!("in[{}]", i + 1))).collect();
        assert_eq!((terminal, elements), (Terminal::Completed, expected));

        // A negative offset: work-item 32, the second wave's first, reads the element before.
        let kernel = lower(&COPY.replace(load, "global_load_b32 v1, v0, s[0:1] offset:-4"));
        let mut interp = interpreter(&kernel, &arrays(64));
        run(&mut interp, &kernel, &[0, 1, 2, 3, 4]).unwrap();
        assert_eq!(vgpr(&interp, 0, 1).unwrap(), "in[31]");
    }

    #[test]
    fn a_vgpr_pair_holds_a_whole_address() {
        // The 64-bit sum of a pointer and the work-item's byte offset, in v[low:low + 1].
        let pair = |low: u8, pointer: u8| {
            let (high, pointer_high) = (low + 1, pointer + 1);
            format!(
                "v_add_co_u32 v{low}, vcc_lo, s{pointer}, v0\n\t\
                 v_add_co_ci_u32_e64 v{high}, null, s{pointer_high}, 0, vcc_lo"
            )
        };
        let load = format!("{}\n\tglobal_load_b32 v1, v[3:4], off", pair(3, 0));
        let store = format!("{}\n\tglobal_store_b32 v[6:7], v1, off", pair(6, 2));
        let source = COPY
            .replace("global_load_b32 v1, v0, s[0:1]", &load)
            .replace("global_store_b32 v0, v1, s[2:3]", &store);
        assert_eq!(run_kernel(&source, 64), run_kernel(COPY, 64));

        let shifted = source.replace("v[3:4], off", "v[3:4], off offset:4");
        let expected: Vec<_> = (0..64).map(|i| (i, format!("in[{}]", i + 1))).collect();
        assert_eq!(run_kernel(&shifted, 65), (Terminal::Completed, expected));

        // The pair's second register is the high word of the address.
        let high = source.replace(
            "\tglobal_load_b32",
            "\tv_mov_b32_e32 v4, 1\n\tglobal_load_b32",
        );
        let outside = Terminal::Aborted {
            wave: WaveId(0),
            pc: InstrId(6),
            error: EvalError::GlobalRead {
                address: 0x1_0000_2000,
            },
        };
        assert_eq!(run_kernel(&high, 64).0, outside);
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
    fn a_buffer_load_reads_zero_outside_its_buffer() {
        // The buffer holds the words of the first 32 of the 64 work-items.
        let per_lane = "buffer_load_b32 v1, v0, s[4:7], null offen";
        let source = with_buffer(BASE_HIGH, 128, 0x3002_0000, per_lane);
        let element = |i| {
            if i < 32 {
                format!("in[{i}]")
            } else {
                "0".into()
            }
        };
        let expected: Vec<_> = (0..64).map(|i| (i, element(i))).collect();
        assert_eq!(run_kernel(&source, 64), (Terminal::Completed, expected));

        // Without a per-lane offset every lane reads the word at byte 4 + 8, or at 120 + 8.
        let shared = |scalar: u32| {
            let load =
                format!("s_mov_b32 s8, {scalar}\n\tbuffer_load_b32 v1, off, s[4:7], s8 offset:8");
            run_kernel(&with_buffer(BASE_HIGH, 128, 0x3002_0000, &load), 64).1
        };
        assert!(shared(4).iter().all(|(_, value)| value == "in[3]"));
        assert!(shared(120).iter().all(|(_, value)| value == "0"));
    }

    #[test]
    fn a_16_bit_buffer_load_reads_one_bf16_element() {
        let load = |records, line: &str, arrays: &[ArrayDef]| {
            run_on(&with_buffer(BASE_HIGH, records, 0x3002_0000, line), arrays)
        };
        // Stored as a word at 4i, a loaded element lies below +0.
        let stored = |element: fn(u64) -> String| -> Vec<_> {
            let half = |i| if i % 2 == 0 { element(i) } else { "0".into() };
            (0..128).map(|i| (i, half(i))).collect()
        };

        // The buffer's 126 bytes hold the elements at 4i of the first 32 of the 64 work-items.
        let per_lane = "buffer_load_u16 v1, v0, s[4:7], null offen";
        let inside = |i| {
            if i < 64 {
                format!("in[{i}]")
            } else {
                "0".into()
            }
        };
        let loaded = load(126, per_lane, &bf16_arrays(128));
        assert_eq!(loaded, (Terminal::Completed, stored(inside)));

        // The buffer's last two bytes are an element; one byte is outside, and reads zero.
        let shared = |records, offset: u32| {
            let line = format!("buffer_load_u16 v1, off, s[4:7], null offset:{offset}");
            load(records, &line, &bf16_arrays(128))
        };
        let last = (Terminal::Completed, stored(|_| "in[62]".into()));
        assert_eq!(shared(126, 124), last);
        let zero = (Terminal::Completed, stored(|_| "0".into()));
        assert_eq!(shared(126, 125), zero);

        // Two bytes of two elements are no element, and a word's 16 bits are unknown.
        let unread = |address| Terminal::Aborted {
            wave: WaveId(0),
            pc: InstrId(7),
            error: EvalError::GlobalRead { address },
        };
        assert_eq!(shared(127, 125).0, unread(0x207d));
        assert_eq!(load(126, per_lane, &arrays(64)).0, unread(0x2000));

        // Only a wait on the load counter completes the load.
        let kernel = with_buffer(BASE_HIGH, 126, 0x3002_0000, per_lane);
        let waiting = kernel.replace("s_wait_loadcnt 0x0", "s_wait_dscnt 0x0");
        let pending = Terminal::Aborted {
            wave: WaveId(0),
            pc: InstrId(9),
            error: EvalError::PendingVgpr {
                lane: 0,
                reg: Vgpr(1),
            },
        };
        assert_eq!(run_on(&waiting, &bf16_arrays(128)).0, pending);
    }

    #[test]
    fn a_16_bit_buffer_store_writes_one_bf16_element() {
        // The copy kernel storing through a buffer over the first `records` bytes of `out`.
        let through = |records: u32, store: &str| {
            let lines = [
                "s_mov_b32 s4, s2",
                "s_and_b32 s5, s3, 0xffff",
                &format!("s_mov_b32 s6, {records}"),
                "s_mov_b32 s7, 0x30020000",
                store,
            ];
            COPY.replace("global_store_b32 v0, v1, s[2:3]", &lines.join("\n\t"))
        };
        let per_lane = "buffer_store_b16 v1, v0, s[4:7], null offen";
        let [input, output] = bf16_arrays(128);
        let bf16 = [input.clone(), output.clone()];
        let [word_input, word_output] = arrays(64);

        // Each work-item stores the low half of its word, in[2i], at byte 4i: the buffer's last
        // two bytes are an element, and a store with one byte outside is dropped.
        let lows = |count: u64| -> Vec<_> {
            let low = |i| (2 * i, format!("in[{}]", 2 * i));
            (0..count).map(low).collect()
        };
        let stored = run_on(&through(126, per_lane), &bf16);
        assert_eq!(stored, (Terminal::Completed, lows(32)));
        let short = run_on(&through(125, per_lane), &bf16);
        assert_eq!(short, (Terminal::Completed, lows(31)));

        // A concrete word's low half is the bf16 value of its bits.
        let constant = through(126, per_lane).replace(
            "global_load_b32 v1, v0, s[0:1]",
            "v_mov_b32_e32 v1, 0x40003f80",
        );
        let ones: Vec<_> = (0..32u64).map(|i| (2 * i, "1".to_owned())).collect();
        assert_eq!(run_on(&constant, &bf16), (Terminal::Completed, ones));

        let aborted = |source: &str, arrays: &[ArrayDef], error| {
            let terminal = Terminal::Aborted {
                wave: WaveId(0),
                pc: InstrId(9),
                error,
            };
            assert_eq!(run_on(source, arrays).0, terminal);
        };
        // Two bytes of two elements are no element, and neither is half a word of an f32 output.
        let odd = "buffer_store_b16 v1, v0, s[4:7], null offen offset:1";
        let unwritten = |address| EvalError::GlobalWrite { address };
        aborted(&through(126, odd), &bf16, unwritten(0x3001));
        let words = [input, word_output];
        aborted(&through(126, per_lane), &words, unwritten(0x3000));
        // A symbolic word has no known halves.
        let symbols = [word_input, output];
        let invalid = EvalError::InvalidBf16Output { address: 0x3000 };
        aborted(&through(126, per_lane), &symbols, invalid);

        // A store outside the buffer does not read its register.
        let waiting =
            |records| through(records, per_lane).replace("s_wait_loadcnt 0x0", "s_wait_dscnt 0x0");
        let pending = EvalError::PendingVgpr {
            lane: 0,
            reg: Vgpr(1),
        };
        aborted(&waiting(126), &bf16, pending);
        assert_eq!(run_on(&waiting(0), &bf16), (Terminal::Completed, vec![]));
    }

    #[test]
    fn rejects_a_buffer_resource_it_does_not_model() {
        let load = "buffer_load_b32 v1, v0, s[4:7], null offen";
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
    fn a_hint_or_a_delay_changes_no_output() {
        let load = "global_load_b32 v1, v0, s[0:1]";
        let hinted = |hint: &str| COPY.replace(load, &format!("{hint}\n\t{load}"));
        let delay = "s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)";

        assert_eq!(
            run_kernel(&hinted("s_clause 0x0"), 64),
            run_kernel(COPY, 64)
        );
        assert_eq!(run_kernel(&hinted(delay), 64), run_kernel(COPY, 64));
        let wait = "s_wait_alu depctr_sa_sdst(0)";
        assert_eq!(run_kernel(&hinted(wait), 64), run_kernel(COPY, 64));
        assert_eq!(run_kernel(&hinted("s_nop 0"), 64), run_kernel(COPY, 64));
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
    fn a_branch_is_taken_only_under_its_condition() {
        let lines = [
            "s_mov_b32 s4, 0",
            "s_mov_b32 s5, 2",
            ".Lloop:",
            "s_add_co_i32 s4, s4, 1",
            "s_add_co_i32 s5, s5, -1",
            "s_cmp_lg_u32 s5, 0",
            "s_cbranch_scc1 .Lloop",
            "s_cbranch_scc0 .Lskip",
            "s_mov_b32 s4, 7",
            ".Lskip:",
            "v_lshlrev_b32_e32 v0, s4, v0",
        ];
        let looped = COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", &lines.join("\n\t"));

        // Two rounds leave the copy kernel's shift count in s4; SCC is then clear, so the
        // second branch skips the move.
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
    fn a_branch_on_vcc_asks_whether_any_lane_passed() {
        let lines = [
            "s_mov_b32 s4, 0",
            "v_cmp_eq_u32_e64 vcc_lo, 5, v0",
            "s_cbranch_vccnz .Lsome",
            "s_add_co_i32 s4, s4, 2",
            ".Lsome:",
            "s_cbranch_vccz .Lnone",
            "s_add_co_i32 s4, s4, 2",
            ".Lnone:",
            "v_lshlrev_b32_e32 v0, s4, v0",
        ];
        let branched = COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", &lines.join("\n\t"));

        // Only work-item 5 passes, a lane of the first wave: that wave skips the first add and
        // the second wave the second, so each shifts by the copy kernel's count.
        assert_eq!(run_kernel(&branched, 64), run_kernel(COPY, 64));

        let aborted = |branch: &str, pc, error| {
            let source = COPY.replace("s_endpgm", &format!(".Lend:\n\t{branch} .Lend\n\ts_endpgm"));
            let (wave, pc) = (WaveId(0), InstrId(pc));
            assert_eq!(
                run_kernel(&source, 64).0,
                Terminal::Aborted { wave, pc, error }
            );
        };
        // No comparison wrote the VCC this branch reads.
        let unwritten = EvalError::UninitializedVcc { lane: 0 };
        aborted("s_cbranch_vccz", 6, unwritten);
        // The comparison of an input element leaves a bit no branch can decide on.
        let compared = "v_cmp_lt_f32_e32 vcc_lo, 0, v1\n\ts_cbranch_vccnz";
        aborted(compared, 7, EvalError::SymbolicVcc { lane: 0 });
    }

    #[test]
    fn a_branch_on_exec_finds_every_lane_active() {
        let lines = [
            "s_mov_b32 s4, 0",
            "s_cbranch_execnz .Lsome",
            "s_add_co_i32 s4, s4, 2",
            ".Lsome:",
            "s_cbranch_execz .Lnone",
            "s_add_co_i32 s4, s4, 2",
            ".Lnone:",
            "v_lshlrev_b32_e32 v0, s4, v0",
        ];
        let branched = COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", &lines.join("\n\t"));

        // Each wave skips the first add and runs the second, so it shifts by the copy kernel's
        // count.
        assert_eq!(run_kernel(&branched, 64), run_kernel(COPY, 64));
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

    /// Run the copy kernel on 256 bytes of LDS with `lines` in front of its store, `v2` holding
    /// the address 128 bytes on: how it ended, element 0 of `out`, and the graph's conclusion.
    fn run_exchange(lines: &[&str]) -> (Terminal, String, revolta_graph::GraphConclusion) {
        let store = "global_store_b32 v0, v1, s[2:3]";
        let lines = [&["v_xor_b32_e32 v2, 128, v0"], lines, &[store]].concat();
        let source = COPY
            .replace("group_segment_fixed_size 0", "group_segment_fixed_size 256")
            .replace(store, &lines.join("\n\t"));
        let kernel = lower(&source);
        let mut interp = interpreter(&kernel, &arrays(64));
        let terminal = interp.run(&kernel);

        let (graph, outputs) = interp.finish(revolta_graph::Terminal::Completed);
        let first = outputs.arena.display_expr(outputs.outputs[0].1[0].1);
        let conclusion = revolta_graph::check_graph(&graph).conclusion();
        (terminal, first, conclusion)
    }

    #[test]
    fn waves_exchange_lds_words_across_the_barrier() {
        let (store, load, done) = (
            "ds_store_b32 v0, v1",
            "ds_load_b32 v1, v2",
            "s_wait_dscnt 0x0",
        );
        let (signal, wait) = ("s_barrier_signal -1", "s_barrier_wait -1");

        // Work-item 0 reads the word work-item 32 wrote, 128 bytes on.
        let verified = revolta_graph::GraphConclusion::Verified;
        let read = (Terminal::Completed, "in[32]".to_owned(), verified);
        assert_eq!(run_exchange(&[store, done, signal, wait, load, done]), read);
        // The wave runs on between its signal and its wait.
        let between = "v_mov_b32_e32 v3, v0";
        let apart = [store, done, signal, between, wait, load, done];
        assert_eq!(run_exchange(&apart), read);

        // A store still in flight at the signal races the other wave's load, also when it
        // completes in front of the wait.
        let rejected = revolta_graph::GraphConclusion::Rejected;
        let in_flight = [
            vec![store, signal, wait, load, done],
            vec![store, signal, done, wait, load, done],
            vec![signal, store, done, wait, load, done],
        ];
        for lines in in_flight {
            let (terminal, _, conclusion) = run_exchange(&lines);
            assert_eq!((terminal, conclusion), (Terminal::Completed, rejected));
        }
    }

    #[test]
    fn a_round_waits_for_the_signal_that_ended_the_round_before() {
        let lines = [
            "s_mov_b32 s4, 2",
            "s_barrier_signal -1",
            ".Lround:",
            "s_add_co_i32 s4, s4, -1",
            "s_barrier_wait -1",
            "ds_store_b32 v0, v1",
            "s_wait_dscnt 0x0",
            "s_barrier_signal -1",
            "s_barrier_wait -1",
            "ds_load_b32 v1, v2",
            "s_wait_dscnt 0x0",
            "s_cmp_lg_u32 s4, 0",
            "s_barrier_signal -1",
            "s_cbranch_scc1 .Lround",
        ];

        // Two rounds hand each element to the other wave and back. No wave waits for the
        // signal that ends the last round.
        let verified = revolta_graph::GraphConclusion::Verified;
        let back = (Terminal::Completed, "in[0]".to_owned(), verified);
        assert_eq!(run_exchange(&lines), back);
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

        let twice = aborted(0, 7, BarrierMisuse::SignalTwice);
        assert_eq!(end_with(&[signal, signal, wait]), twice);
        let unsignaled = aborted(0, 6, BarrierMisuse::WaitWithoutSignal);
        assert_eq!(end_with(&[wait]), unsignaled);
        // The second wave passes its first wait once both signaled.
        let again = aborted(1, 8, BarrierMisuse::WaitWithoutSignal);
        assert_eq!(end_with(&[signal, wait, wait]), again);
    }

    #[test]
    fn a_wave_may_exit_instead_of_signaling_but_not_on_a_signal_another_waits_for() {
        let (signal, wait) = ("s_barrier_signal -1", "s_barrier_wait -1");
        // Only work-item 5 passes, a lane of the first wave.
        let compare = "v_cmp_eq_u32_e64 vcc_lo, 20, v0";
        let (first_leaves, second_leaves) = ("s_cbranch_vccnz .Lend", "s_cbranch_vccz .Lend");

        // The second wave exits without a signal, which completes the first wave's wait.
        let unsignaled = [compare, second_leaves, signal, wait, ".Lend:"];
        assert_eq!(end_with(&unsignaled), Terminal::Completed);
        // No wave waits for the signal each wave exits on.
        assert_eq!(end_with(&[signal, wait, signal]), Terminal::Completed);

        // One wave exits on its signal and the other waits for it, in either order.
        let aborted = |pc| Terminal::Aborted {
            wave: WaveId(1),
            pc: InstrId(pc),
            error: EvalError::BarrierMisuse(BarrierMisuse::SignalThenExit),
        };
        let at_the_wait = [signal, compare, first_leaves, wait, ".Lend:"];
        assert_eq!(end_with(&at_the_wait), aborted(9));
        let at_the_exit = [signal, compare, second_leaves, wait, ".Lend:"];
        assert_eq!(end_with(&at_the_exit), aborted(10));
    }

    #[test]
    fn a_cache_invalidation_counts_as_a_load_in_flight() {
        let wait = "s_wait_loadcnt 0x0";
        let loaded = |lines: &str| {
            let kernel = lower(&COPY.replace(wait, lines));
            let mut interp = interpreter(&kernel, &arrays(64));
            run(&mut interp, &kernel, &[0, 1, 2, 3, 4, 5]).unwrap();
            vgpr(&interp, 0, 1)
        };

        // The wait leaves the invalidation outstanding and completes the load before it.
        let counted = "global_inv scope:SCOPE_SE\n\ts_wait_loadcnt 0x1";
        assert_eq!(loaded(counted).unwrap(), "in[32]");

        // Without it, the same wait leaves the load itself outstanding.
        let pending = EvalError::PendingVgpr {
            lane: 0,
            reg: Vgpr(1),
        };
        assert_eq!(
            loaded("s_wait_loadcnt 0x1\n\ts_wait_loadcnt 0x1"),
            Err(pending)
        );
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
}
