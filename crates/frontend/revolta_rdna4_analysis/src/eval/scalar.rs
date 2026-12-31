//! Scalar instructions (memory, moves, ALU operations, comparisons, no-ops and waits) for a
//! wave, as another `impl Interpreter`. The integer ALU operates on concrete words, the float
//! operations on reals.

use revolta_expr::symbolic_full::{ExprId, Real, Type, Width};

use crate::ir::{
    LoweredInstr, ScalarCmpOp, ScalarLoadDst, ScalarOp32, ScalarShift64, ScalarSrc, ScalarSrc64,
    ScalarUnaryOp32, ScalarUnaryOpF32, Sgpr,
};

use super::wave::{WaveId, WaveRegisters, f32_from_bits, truncate_to_u32};
use super::{EvalError, Interpreter};

const F32: Type = Type::Float(Width(32));

/// Read-only kernel argument bytes at a concrete device address.
pub(super) struct KernargBuffer<'a> {
    pub address: u64,
    pub bytes: &'a [u8],
}

impl KernargBuffer<'_> {
    fn load_dwords<const N: usize>(&self, address: u64) -> Result<[u32; N], EvalError> {
        // Require the entire read to lie inside the argument buffer.
        let bytes = address
            .checked_sub(self.address)
            .and_then(|offset| usize::try_from(offset).ok())
            .and_then(|start| start.checked_add(4 * N).map(|end| (start, end)))
            .and_then(|(start, end)| self.bytes.get(start..end))
            .ok_or(EvalError::KernargRead { address })?;

        Ok(std::array::from_fn(|i| {
            let start = i * 4;
            u32::from_le_bytes([
                bytes[start],
                bytes[start + 1],
                bytes[start + 2],
                bytes[start + 3],
            ])
        }))
    }
}

impl Interpreter<'_> {
    /// Execute a scalar instruction once for `wave`. Instructions must have passed lowering.
    pub(crate) fn execute_scalar(
        &mut self,
        wave: WaveId,
        instruction: &LoweredInstr,
    ) -> Result<(), EvalError> {
        match instruction {
            LoweredInstr::ScalarLoad { dst, base, offset } => match *dst {
                ScalarLoadDst::B64(regs) => self.scalar_load(wave, regs, *base, *offset),
                ScalarLoadDst::B128(regs) => self.scalar_load(wave, regs, *base, *offset),
            },
            LoweredInstr::MovScalar32 { dst, src } => {
                let registers = &mut self.waves[wave].registers;
                let value = match *src {
                    ScalarSrc::Sgpr(reg) => registers.read_sgpr(reg)?,
                    ScalarSrc::Const(bits) => self.arena.int(i64::from(bits)),
                };
                registers.write_sgpr(*dst, value)
            }
            LoweredInstr::ScalarOp32 {
                op,
                dst,
                src0,
                src1,
            } => {
                let a = match (op, src0) {
                    (ScalarOp32::BfeU32, ScalarSrc::Sgpr(Sgpr::TTMP8)) => {
                        self.read_ttmp8_field(wave, *src1)?
                    }
                    _ => self.read_scalar_word(wave, *src0)?,
                };
                let b = self.read_scalar_word(wave, *src1)?;
                let (value, scc) = scalar_op32(&self.waves[wave].registers, *op, a, b)?;
                self.write_scalar_word(wave, *dst, value, scc)
            }
            LoweredInstr::ScalarUnary32 { op, dst, src } => {
                let word = self.read_scalar_word(wave, *src)?;
                let (value, scc) = match op {
                    ScalarUnaryOp32::AbsI32 => ((word as i32).unsigned_abs(), Some(word != 0)),
                };
                self.write_scalar_word(wave, *dst, value, scc)
            }
            LoweredInstr::ScalarUnaryF32 { op, dst, src } => {
                let value = match op {
                    ScalarUnaryOpF32::CvtF32U32 => {
                        let word = self.read_scalar_word(wave, *src)?;
                        self.arena.real(Real::from_i64(i64::from(word)))
                    }
                    ScalarUnaryOpF32::CvtU32F32 => {
                        let a = self.read_scalar_f32(wave, *src)?;
                        let truncated =
                            truncate_to_u32(&self.arena, a).ok_or_else(|| match *src {
                                ScalarSrc::Sgpr(reg) => EvalError::SymbolicSgpr(reg),
                                ScalarSrc::Const(_) => unreachable!("a float constant is concrete"),
                            })?;
                        self.arena.int(i64::from(truncated))
                    }
                    ScalarUnaryOpF32::RcpF32 => {
                        let a = self.read_scalar_f32(wave, *src)?;
                        self.arena.rcp(F32, a)
                    }
                };
                self.waves[wave].registers.write_sgpr(*dst, value)
            }
            LoweredInstr::ScalarMulF32 { dst, src0, src1 } => {
                let a = self.read_scalar_f32(wave, *src0)?;
                let b = self.read_scalar_f32(wave, *src1)?;
                let value = self.arena.mul(F32, a, b);
                self.waves[wave].registers.write_sgpr(*dst, value)
            }
            LoweredInstr::AddScalar64 { dst, src0, src1 } => {
                let a = self.read_scalar64(wave, *src0)?;
                let b = self.read_scalar64(wave, *src1)?;
                let registers = &mut self.waves[wave].registers;
                registers.write_sgpr_pair(&mut self.arena, *dst, a.wrapping_add(b))
            }
            LoweredInstr::ShiftScalar64 {
                op,
                dst,
                src,
                shift,
            } => {
                let value = self.read_scalar64(wave, *src)?;
                let shift = self.read_scalar_word(wave, *shift)? & 63;
                let value = match op {
                    ScalarShift64::LShlB64 => value << shift,
                };
                let registers = &mut self.waves[wave].registers;
                registers.write_scc(value != 0);
                registers.write_sgpr_pair(&mut self.arena, *dst, value)
            }
            LoweredInstr::ScalarCmp { op, src0, src1 } => {
                let a = self.read_scalar_word(wave, *src0)?;
                let b = self.read_scalar_word(wave, *src1)?;
                let scc = match op {
                    ScalarCmpOp::LgU32 => a != b,
                    ScalarCmpOp::GeU32 => a >= b,
                };
                self.waves[wave].registers.write_scc(scc);
                Ok(())
            }
            LoweredInstr::WaitCnt {
                loadcnt,
                dscnt,
                kmcnt,
            } => {
                // LLVM assumes scalar loads return out of order, so only kmcnt 0 says which are
                // ready; a partial wait with one in flight is not modeled.
                let scalar_load_in_flight = !self.waves[wave].km_in_flight.is_empty();
                if kmcnt.is_some_and(|n| n != 0) && scalar_load_in_flight {
                    return Err(EvalError::UnsupportedInstruction);
                }

                if let Some(outstanding) = loadcnt {
                    self.wait_load(wave, usize::from(*outstanding));
                }
                if let Some(outstanding) = dscnt {
                    self.wait_ds(wave, usize::from(*outstanding));
                }
                if let Some(outstanding) = kmcnt {
                    self.wait_km(wave, usize::from(*outstanding));
                }
                Ok(())
            }
            LoweredInstr::Nop => Ok(()),
            _ => Err(EvalError::UnsupportedInstruction),
        }
    }

    fn read_scalar_word(&self, wave: WaveId, src: ScalarSrc) -> Result<u32, EvalError> {
        match src {
            ScalarSrc::Sgpr(reg) => self.waves[wave].registers.read_sgpr_word(&self.arena, reg),
            ScalarSrc::Const(bits) => Ok(bits),
        }
    }

    /// A scalar source as an f32 operand; a constant is the float its bits encode.
    fn read_scalar_f32(&mut self, wave: WaveId, src: ScalarSrc) -> Result<ExprId, EvalError> {
        match src {
            ScalarSrc::Sgpr(reg) => {
                let registers = &self.waves[wave].registers;
                registers.read_f32_sgpr(&mut self.arena, reg)
            }
            ScalarSrc::Const(bits) => {
                f32_from_bits(&mut self.arena, bits).ok_or(EvalError::InvalidFloatConstant(bits))
            }
        }
    }

    /// ttmp8 as an extract of the field `field` reads it. Bits 29:25 hold the wave's index in
    /// its workgroup; the others hold the dispatch's index and two flags, which no launch
    /// fixes, so they stay unwritten.
    fn read_ttmp8_field(&self, wave: WaveId, field: ScalarSrc) -> Result<u32, EvalError> {
        const WAVE_INDEX: u32 = 31 << 25;
        let field = self.read_scalar_word(wave, field)?;
        if (field_mask(field) << (field & 31)) & !WAVE_INDEX != 0 {
            return Err(EvalError::UninitializedSgpr(Sgpr::TTMP8));
        }
        Ok(wave.0 << 25)
    }

    /// Write `value` to `dst`, and `scc` to SCC unless the operation leaves it unchanged.
    fn write_scalar_word(
        &mut self,
        wave: WaveId,
        dst: Sgpr,
        value: u32,
        scc: Option<bool>,
    ) -> Result<(), EvalError> {
        let value = self.arena.int(i64::from(value));
        let registers = &mut self.waves[wave].registers;
        registers.write_sgpr(dst, value)?;
        if let Some(scc) = scc {
            registers.write_scc(scc);
        }
        Ok(())
    }

    /// A 64-bit source's concrete value.
    fn read_scalar64(&self, wave: WaveId, src: ScalarSrc64) -> Result<u64, EvalError> {
        match src {
            ScalarSrc64::Sgprs(pair) => {
                let registers = &self.waves[wave].registers;
                registers.read_sgpr_pair(&self.arena, pair)
            }
            ScalarSrc64::Const(value) => Ok(value),
        }
    }

    /// Load `N` words of kernel arguments into `dst`, pending until a wait.
    fn scalar_load<const N: usize>(
        &mut self,
        wave: WaveId,
        dst: [Sgpr; N],
        base: [Sgpr; 2],
        offset: u32,
    ) -> Result<(), EvalError> {
        let registers = &mut self.waves[wave].registers;
        // Read both address words before marking any overlapping destinations pending.
        let base_address = registers.read_concrete_address(&self.arena, base)?;

        // What RDNA 4 does with the low two bits of an address component is not modeled.
        if !base_address.is_multiple_of(4) || !offset.is_multiple_of(4) {
            return Err(EvalError::UnsupportedInstruction);
        }
        let address = base_address
            .checked_add(u64::from(offset))
            .ok_or(EvalError::AddressOverflow)?;
        address
            .checked_add(4 * N as u64 - 1)
            .ok_or(EvalError::AddressOverflow)?;

        let values = self
            .kernarg
            .load_dwords::<N>(address)?
            .map(|word| self.arena.int(i64::from(word)));
        registers.start_scalar_load(dst, values)?;

        self.waves[wave].km_in_flight.push_back(dst.to_vec());
        Ok(())
    }
}

/// `a op b` and the SCC it writes, `None` when the operation leaves SCC unchanged.
fn scalar_op32(
    registers: &WaveRegisters,
    op: ScalarOp32,
    a: u32,
    b: u32,
) -> Result<(u32, Option<bool>), EvalError> {
    let scc_if_nonzero = |value: u32| (value, Some(value != 0));
    Ok(match op {
        ScalarOp32::AddI32 => {
            let (sum, overflow) = (a as i32).overflowing_add(b as i32);
            (sum as u32, Some(overflow))
        }
        ScalarOp32::SubI32 => {
            let (difference, overflow) = (a as i32).overflowing_sub(b as i32);
            (difference as u32, Some(overflow))
        }
        ScalarOp32::MulI32 => (a.wrapping_mul(b), None),
        ScalarOp32::MulHiU32 => (((u64::from(a) * u64::from(b)) >> 32) as u32, None),
        ScalarOp32::MinI32 => {
            let (a, b) = (a as i32, b as i32);
            (a.min(b) as u32, Some(a < b))
        }
        ScalarOp32::MinU32 => (a.min(b), Some(a < b)),
        ScalarOp32::AndB32 => scc_if_nonzero(a & b),
        ScalarOp32::XorB32 => scc_if_nonzero(a ^ b),
        ScalarOp32::LShlB32 => scc_if_nonzero(a << (b & 31)),
        ScalarOp32::LShrB32 => scc_if_nonzero(a >> (b & 31)),
        ScalarOp32::AShrI32 => scc_if_nonzero(((a as i32) >> (b & 31)) as u32),
        ScalarOp32::BfeU32 => scc_if_nonzero((a >> (b & 31)) & field_mask(b)),
        ScalarOp32::CSelectB32 => (if registers.read_scc()? { a } else { b }, None),
    })
}

/// The mask of a field `field[22:16]` bits wide, before its shift to bit `field[4:0]`.
fn field_mask(field: u32) -> u32 {
    let width = ((field >> 16) & 0x7f).min(32);
    ((1_u64 << width) - 1) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::WorkgroupLaunch;
    use crate::frontend::parse::parse_kernel;
    use crate::ir::LoweredKernel;
    use crate::lower::lower_kernel;

    const COPY: &str = include_str!("../../../../revolta_pipeline/tests/rdna4/success/copy.s");

    const WAVE: WaveId = WaveId(0);
    const LAUNCH: WorkgroupLaunch = WorkgroupLaunch {
        kernarg_address: 0x1000,
        workgroup_size: (32, 1, 1),
        workgroup_id: (0, 0, 0),
        grid_size: (1, 1, 1),
        dynamic_lds_bytes: 0,
    };

    fn lower(source: &str) -> LoweredKernel {
        lower_kernel(&parse_kernel(source, "copy").unwrap()).unwrap()
    }

    fn interpreter<'a>(
        kernel: &LoweredKernel,
        launch: &WorkgroupLaunch,
        kernarg: &'a [u8],
    ) -> Interpreter<'a> {
        let provenance = crate::analysis::provenance(kernel, launch);
        Interpreter::new(kernel, launch, kernarg, &[], provenance).unwrap()
    }

    /// The copy kernel's arguments: the addresses of its input and output arrays.
    fn kernarg() -> Vec<u8> {
        [0x2000u64, 0x3000]
            .into_iter()
            .flat_map(u64::to_le_bytes)
            .collect()
    }

    #[test]
    fn a_select_reads_the_scc_a_comparison_wrote() {
        let launch = WorkgroupLaunch {
            workgroup_id: (2, 0, 0),
            grid_size: (3, 1, 1),
            ..LAUNCH
        };
        // ttmp9 holds the workgroup's X, 2. The comparison is unsigned: 1 is below 0xffffffff.
        let lines = [
            "s_cmp_ge_u32 ttmp9, 2",
            "s_cselect_b32 s2, 7, 9",
            "s_cmp_ge_u32 ttmp9, 3",
            "s_cselect_b32 s3, 7, 9",
            "s_cmp_ge_u32 1, -1",
            "s_cselect_b32 s4, 7, 9",
        ];
        let kernel = lower(&COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", &lines.join("\n\t")));
        let kernarg = kernarg();
        let mut interp = interpreter(&kernel, &launch, &kernarg);
        for instruction in &kernel.instructions.as_slice()[1..=lines.len()] {
            interp.execute_scalar(WAVE, instruction).unwrap();
        }
        let registers = &interp.waves[WAVE].registers;
        let word = |reg| registers.read_sgpr_word(&interp.arena, Sgpr(reg));
        assert_eq!([word(2), word(3), word(4)], [Ok(7), Ok(9), Ok(9)]);

        // No instruction has written the SCC a select reads.
        let unwritten = WaveRegisters::default();
        let select = scalar_op32(&unwritten, ScalarOp32::CSelectB32, 1, 2);
        assert_eq!(select, Err(EvalError::UninitializedScc));
    }

    #[test]
    fn a_shift_or_bitwise_result_sets_scc_when_it_is_nonzero() {
        let registers = WaveRegisters::default();
        let compute = |op, a, b| scalar_op32(&registers, op, a, b);
        let and = |a, b| compute(ScalarOp32::AndB32, a, b);
        assert_eq!(and(0x0005_0003, 0xffff), Ok((3, Some(true))));
        assert_eq!(and(0x0005_0000, 0xffff), Ok((0, Some(false))));
        assert_eq!(compute(ScalarOp32::XorB32, 6, 3), Ok((5, Some(true))));

        // A shift uses its count's low five bits: 33 shifts by one.
        let left = compute(ScalarOp32::LShlB32, 0x8000_0003, 33);
        assert_eq!(left, Ok((6, Some(true))));
        let right = compute(ScalarOp32::LShrB32, 0x8000_0000, 33);
        assert_eq!(right, Ok((0x4000_0000, Some(true))));
        // An arithmetic shift fills with the sign bit.
        let arithmetic = |a, b| compute(ScalarOp32::AShrI32, a, b);
        assert_eq!(arithmetic(0x8000_0000, 33), Ok((0xc000_0000, Some(true))));
        assert_eq!(arithmetic(2, 31), Ok((0, Some(false))));
    }

    #[test]
    fn extracts_a_field_of_a_word() {
        let registers = WaveRegisters::default();
        let field = |a, b| scalar_op32(&registers, ScalarOp32::BfeU32, a, b);
        // Eight bits at bit 4; of the field word only bits 4:0 and 22:16 count.
        assert_eq!(field(0xdead_beef, 0x0008_0004), Ok((0xee, Some(true))));
        assert_eq!(field(0xdead_beef, 0xff88_ffe4), Ok((0xee, Some(true))));
        // A width of 32 or more takes every bit from the offset up, a width of zero none.
        assert_eq!(field(0xdead_beef, 0x0040_0010), Ok((0xdead, Some(true))));
        assert_eq!(field(0xdead_beef, 0x0000_0010), Ok((0, Some(false))));
    }

    #[test]
    fn a_field_extract_reads_the_waves_index_from_ttmp8() {
        let launch = WorkgroupLaunch {
            workgroup_size: (256, 1, 1),
            ..LAUNCH
        };
        // Bits 29:25, a field inside them, a wider one and a plain read.
        let lines = [
            "s_bfe_u32 s2, ttmp8, 0x50019",
            "s_bfe_u32 s3, ttmp8, 0x2001a",
            "s_bfe_u32 s4, ttmp8, 0x60019",
            "s_and_b32 s5, ttmp8, -1",
        ];
        let kernel = lower(&COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", &lines.join("\n\t")));
        let kernarg = kernarg();
        let mut interp = interpreter(&kernel, &launch, &kernarg);
        let instructions = kernel.instructions.as_slice();
        let wave = WaveId(5);

        interp.execute_scalar(wave, &instructions[1]).unwrap();
        interp.execute_scalar(wave, &instructions[2]).unwrap();
        let registers = &interp.waves[wave].registers;
        let word = |reg| registers.read_sgpr_word(&interp.arena, Sgpr(reg));
        assert_eq!((word(2), word(3)), (Ok(5), Ok(2)));

        // The other bits hold the dispatch's index and two flags.
        for instruction in &instructions[3..=4] {
            let unwritten = EvalError::UninitializedSgpr(Sgpr::TTMP8);
            assert_eq!(interp.execute_scalar(wave, instruction), Err(unwritten));
        }
    }

    #[test]
    fn computes_scalar_arithmetic_and_its_scc() {
        let registers = WaveRegisters::default();
        let compute = |op, a: i32, b: i32| {
            let (value, scc) = scalar_op32(&registers, op, a as u32, b as u32).unwrap();
            (value as i32, scc)
        };
        let (min, max) = (i32::MIN, i32::MAX);

        // SCC is the signed overflow of a sum or a difference.
        assert_eq!(compute(ScalarOp32::AddI32, max, 1), (min, Some(true)));
        assert_eq!(compute(ScalarOp32::AddI32, -1, 1), (0, Some(false)));
        assert_eq!(compute(ScalarOp32::SubI32, 0, min), (min, Some(true)));
        assert_eq!(compute(ScalarOp32::SubI32, 3, 5), (-2, Some(false)));

        // A product leaves SCC unchanged; the high word of the unsigned 0xffff_ffff * 2 is 1.
        assert_eq!(compute(ScalarOp32::MulI32, 0x10003, -2), (-0x20006, None));
        assert_eq!(compute(ScalarOp32::MulHiU32, -1, 2), (1, None));
    }

    #[test]
    fn takes_the_signed_minimum_of_two_words() {
        let registers = WaveRegisters::default();
        let minimum = |a: i32, b: i32| {
            let (value, scc) =
                scalar_op32(&registers, ScalarOp32::MinI32, a as u32, b as u32).unwrap();
            (value as i32, scc)
        };

        // SCC is whether the first source is the smaller one: clear for equal sources.
        assert_eq!(minimum(-1, 8), (-1, Some(true)));
        assert_eq!(minimum(9, 8), (8, Some(false)));
        assert_eq!(minimum(8, 8), (8, Some(false)));
    }

    #[test]
    fn takes_the_unsigned_minimum_of_two_words() {
        let registers = WaveRegisters::default();
        let minimum = |a, b| scalar_op32(&registers, ScalarOp32::MinU32, a, b).unwrap();

        // 0xffff_ffff is the larger word; SCC is whether the first source is the smaller one.
        assert_eq!(minimum(u32::MAX, 5), (5, Some(false)));
        assert_eq!(minimum(4, 5), (4, Some(true)));
        assert_eq!(minimum(5, 5), (5, Some(false)));
    }

    #[test]
    fn a_comparison_for_inequality_sets_scc_when_the_words_differ() {
        let lines = ["s_cmp_lg_u32 6, 8", "s_cmp_lg_u32 6, 6"];
        let kernel = lower(&COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", &lines.join("\n\t")));
        let kernarg = kernarg();
        let mut interp = interpreter(&kernel, &LAUNCH, &kernarg);
        let scc = kernel.instructions.as_slice()[1..=lines.len()]
            .iter()
            .map(|instruction| {
                interp.execute_scalar(WAVE, instruction).unwrap();
                interp.waves[WAVE].registers.read_scc()
            })
            .collect::<Vec<_>>();
        assert_eq!(scc, [Ok(true), Ok(false)]);
    }

    #[test]
    fn takes_the_absolute_value_of_a_signed_word() {
        // The most negative word has no positive counterpart and stays as it is.
        let lines = [
            "s_abs_i32 s2, -5",
            "s_abs_i32 s3, 0x80000000",
            "s_abs_i32 s4, 0",
        ];
        let kernel = lower(&COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", &lines.join("\n\t")));
        let kernarg = kernarg();
        let mut interp = interpreter(&kernel, &LAUNCH, &kernarg);
        let mut results = Vec::new();
        for (reg, instruction) in (2..).zip(&kernel.instructions.as_slice()[1..=lines.len()]) {
            interp.execute_scalar(WAVE, instruction).unwrap();
            let registers = &interp.waves[WAVE].registers;
            let word = registers.read_sgpr_word(&interp.arena, Sgpr(reg));
            results.push((word, registers.read_scc()));
        }

        // SCC is whether the result is nonzero.
        let expected = [
            (Ok(5), Ok(true)),
            (Ok(0x8000_0000), Ok(true)),
            (Ok(0), Ok(false)),
        ];
        assert_eq!(results, expected);
    }

    #[test]
    fn scales_a_float_reciprocal_into_a_word() {
        // The estimate an unsigned division by 3 starts from: 0x4f7ffffe is 4294966784.0.
        let lines = [
            "s_cmp_ge_u32 1, 2",
            "s_cvt_f32_u32 s3, 3",
            "v_s_rcp_f32 s3, s3",
            "s_mul_f32 s3, s3, 0x4f7ffffe",
            "s_cvt_u32_f32 s3, s3",
            "s_cvt_u32_f32 s4, 0x4f800000",
            "s_cvt_u32_f32 s5, 0xbf800000",
        ];
        let kernel = lower(&COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", &lines.join("\n\t")));
        let kernarg = kernarg();
        let mut interp = interpreter(&kernel, &LAUNCH, &kernarg);
        for instruction in &kernel.instructions.as_slice()[1..=lines.len()] {
            interp.execute_scalar(WAVE, instruction).unwrap();
        }
        let registers = &interp.waves[WAVE].registers;
        let word = |reg| registers.read_sgpr_word(&interp.arena, Sgpr(reg));

        // 4294966784 / 3 is 1431655594.67, which the conversion truncates; 2^32 and -1 lie
        // outside the u32 range.
        assert_eq!(word(3), Ok(1_431_655_594));
        assert_eq!((word(4), word(5)), (Ok(u32::MAX), Ok(0)));
        // No float operation wrote the SCC the comparison cleared.
        assert_eq!(registers.read_scc(), Ok(false));
    }

    #[test]
    fn rejects_scalar_floats_it_cannot_evaluate() {
        let kernarg = kernarg();
        let run = |lines: &[&str]| {
            let kernel = lower(&COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", &lines.join("\n\t")));
            let mut interp = interpreter(&kernel, &LAUNCH, &kernarg);
            kernel.instructions.as_slice()[1..=lines.len()]
                .iter()
                .try_for_each(|instruction| interp.execute_scalar(WAVE, instruction))
        };

        // A register that holds a float has no word for an integer operation.
        let float_as_word = run(&["s_cvt_f32_u32 s3, 3", "s_abs_i32 s4, s3"]);
        assert_eq!(float_as_word, Err(EvalError::SymbolicSgpr(Sgpr(3))));
        // The reciprocal of zero has no value to convert; the error names its register.
        let zero = [
            "s_cvt_f32_u32 s3, 0",
            "v_s_rcp_f32 s3, s3",
            "s_cvt_u32_f32 s4, s3",
        ];
        assert_eq!(run(&zero), Err(EvalError::SymbolicSgpr(Sgpr(3))));

        // 0x7fc00000 encodes a NaN.
        let nan = run(&["s_abs_i32 s2, 0x7fc00000", "v_s_rcp_f32 s3, s2"]);
        assert_eq!(nan, Err(EvalError::InvalidFloatSgpr(Sgpr(2))));
        let nan_constant = run(&["s_cvt_f32_u32 s3, 3", "s_mul_f32 s3, s3, 0x7fc00000"]);
        assert_eq!(
            nan_constant,
            Err(EvalError::InvalidFloatConstant(0x7fc0_0000))
        );
    }

    #[test]
    fn a_64_bit_add_carries_into_the_high_word_and_keeps_scc() {
        // s[2:3] holds 2^33 - 1 and s[4:5] holds 1.
        let lines = [
            "s_mov_b32 s2, -1",
            "s_mov_b32 s3, 1",
            "s_mov_b32 s4, 1",
            "s_mov_b32 s5, 0",
            "s_cmp_ge_u32 2, 1",
            "s_add_nc_u64 s[6:7], s[2:3], s[4:5]",
            "s_add_nc_u64 s[8:9], s[2:3], 0x100",
        ];
        let kernel = lower(&COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", &lines.join("\n\t")));
        let kernarg = kernarg();
        let mut interp = interpreter(&kernel, &LAUNCH, &kernarg);
        for instruction in &kernel.instructions.as_slice()[1..=lines.len()] {
            interp.execute_scalar(WAVE, instruction).unwrap();
        }
        let registers = &interp.waves[WAVE].registers;
        let word = |reg| registers.read_sgpr_word(&interp.arena, Sgpr(reg));

        // The low word's carry reaches the high word.
        assert_eq!([6, 7].map(word), [Ok(0), Ok(2)]);
        assert_eq!([8, 9].map(word), [Ok(0xff), Ok(2)]);
        // The add has no carry out: SCC stays as the comparison set it.
        assert_eq!(registers.read_scc(), Ok(true));
    }

    #[test]
    fn a_64_bit_left_shift_uses_its_counts_low_six_bits() {
        // s[2:3] holds 0x8000_0000_c000_0000; a count of 81 shifts by 17.
        let lines = [
            "s_mov_b32 s2, 0xc0000000",
            "s_mov_b32 s3, 0x80000000",
            "s_mov_b32 s4, 81",
            "s_lshl_b64 s[6:7], s[2:3], 17",
            "s_lshl_b64 s[8:9], s[2:3], s4",
            "s_cselect_b32 s10, 1, 2",
            "s_lshl_b64 s[12:13], s[2:3], 63",
            "s_cselect_b32 s11, 1, 2",
        ];
        let kernel = lower(&COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", &lines.join("\n\t")));
        let kernarg = kernarg();
        let mut interp = interpreter(&kernel, &LAUNCH, &kernarg);
        for instruction in &kernel.instructions.as_slice()[1..=lines.len()] {
            interp.execute_scalar(WAVE, instruction).unwrap();
        }
        let registers = &interp.waves[WAVE].registers;
        let word = |reg| registers.read_sgpr_word(&interp.arena, Sgpr(reg));

        // Bits 31 and 30 land on bits 48 and 47 and bit 63 is shifted out, which sets SCC.
        assert_eq!([6, 7].map(word), [Ok(0), Ok(0x0001_8000)]);
        assert_eq!([8, 9, 10].map(word), [Ok(0), Ok(0x0001_8000), Ok(1)]);
        // A count of 63 shifts every set bit out, which clears SCC.
        assert_eq!([12, 13, 11].map(word), [Ok(0), Ok(0), Ok(2)]);
    }

    #[test]
    fn a_scalar_move_copies_a_register_or_a_constant() {
        let lines = [
            "s_cmp_ge_u32 2, 1",
            "s_mov_b32 s2, 0x31027000",
            "s_mov_b32 s3, s2",
            "s_mov_b32 s4, s9",
        ];
        let kernel = lower(&COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", &lines.join("\n\t")));
        let kernarg = kernarg();
        let mut interp = interpreter(&kernel, &LAUNCH, &kernarg);
        let instructions = kernel.instructions.as_slice();

        for instruction in &instructions[1..=3] {
            interp.execute_scalar(WAVE, instruction).unwrap();
        }
        let registers = &interp.waves[WAVE].registers;
        let copied = registers.read_sgpr_word(&interp.arena, Sgpr(3));
        // A move leaves the SCC the comparison set.
        assert_eq!((copied, registers.read_scc()), (Ok(0x3102_7000), Ok(true)));

        // s9 was never written.
        let unwritten = EvalError::UninitializedSgpr(Sgpr(9));
        assert_eq!(
            interp.execute_scalar(WAVE, &instructions[4]),
            Err(unwritten)
        );
    }

    #[test]
    fn a_scalar_load_is_pending_until_its_wait() {
        let kernel = lower(COPY);
        let kernarg = kernarg();
        let mut interp = interpreter(&kernel, &LAUNCH, &kernarg);
        let [scalar_load, _, wait_kmcnt, ..] = kernel.instructions.as_slice() else {
            panic!("expected the copy kernel's instructions");
        };

        interp.execute_scalar(WAVE, scalar_load).unwrap();
        assert_eq!(
            interp.waves[WAVE].registers.read_sgpr(Sgpr(2)),
            Err(EvalError::PendingSgpr(Sgpr(2)))
        );

        interp.execute_scalar(WAVE, wait_kmcnt).unwrap();
        let registers = &interp.waves[WAVE].registers;
        let words = [0, 1, 2, 3].map(|reg| {
            interp
                .arena
                .as_int_const(registers.read_sgpr(Sgpr(reg)).unwrap())
        });
        assert_eq!(words, [Some(0x2000), Some(0), Some(0x3000), Some(0)]);
    }

    #[test]
    fn a_scalar_load_of_a_pair_reads_two_words() {
        let pair = COPY.replace(
            "s_load_b128 s[0:3], s[0:1], 0x0",
            "s_load_b64 s[2:3], s[0:1], 0x8",
        );
        let kernel = lower(&pair);
        let kernarg = kernarg();
        let mut interp = interpreter(&kernel, &LAUNCH, &kernarg);
        let instructions = kernel.instructions.as_slice();

        interp.execute_scalar(WAVE, &instructions[0]).unwrap();
        interp.execute_scalar(WAVE, &instructions[2]).unwrap();
        let registers = &interp.waves[WAVE].registers;
        let word = |reg| {
            interp
                .arena
                .as_int_const(registers.read_sgpr(Sgpr(reg)).unwrap())
        };

        // The argument pointer stays in s0, s1; s2, s3 hold the second argument.
        assert_eq!(
            [0, 1, 2, 3].map(word),
            [Some(0x1000), Some(0), Some(0x3000), Some(0)]
        );
    }

    #[test]
    fn rejects_scalar_loads_and_waits_it_cannot_execute() {
        let kernarg = kernarg();
        let run = |source: &str, kernarg: &[u8], steps: &[usize]| {
            let kernel = lower(source);
            let mut interp = interpreter(&kernel, &LAUNCH, kernarg);
            let instructions = kernel.instructions.as_slice();
            steps
                .iter()
                .try_for_each(|&step| interp.execute_scalar(WAVE, &instructions[step]))
        };

        // A second load before the wait takes its address from pending registers.
        assert_eq!(
            run(COPY, &kernarg, &[0, 0]),
            Err(EvalError::PendingSgpr(Sgpr(0)))
        );
        assert_eq!(
            run(COPY, &kernarg[..8], &[0]),
            Err(EvalError::KernargRead { address: 0x1000 })
        );

        let partial_wait = COPY.replace("s_wait_kmcnt 0x0", "s_wait_kmcnt 0x1");
        assert_eq!(
            run(&partial_wait, &kernarg, &[0, 2]),
            Err(EvalError::UnsupportedInstruction)
        );

        let unaligned = COPY.replace("s[0:1], 0x0", "s[0:1], 0x2");
        assert_eq!(
            run(&unaligned, &kernarg, &[0]),
            Err(EvalError::UnsupportedInstruction)
        );
    }

    #[test]
    fn rejects_a_scalar_load_past_the_address_space() {
        let top = WorkgroupLaunch {
            kernarg_address: 0xffff_ffff_ffff_fff0,
            ..LAUNCH
        };
        let kernel = lower(&COPY.replace("s[0:1], 0x0", "s[0:1], 0x8"));
        let mut interp = interpreter(&kernel, &top, &[0; 8]);
        let scalar_load = &kernel.instructions.as_slice()[0];

        assert_eq!(
            interp.execute_scalar(WAVE, scalar_load),
            Err(EvalError::AddressOverflow)
        );
    }
}
