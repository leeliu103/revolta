//! Scalar instructions (memory and waits) for a wave, as another `impl Interpreter`.

use crate::ir::{
    LoweredInstr, ScalarCmp64Op, ScalarCmpOp, ScalarDst, ScalarLoadDst, ScalarOp32, ScalarOp64,
    ScalarShift64, ScalarSrc, ScalarSrc64, Sgpr,
};

use super::wave::{WaveId, WaveRegisters};
use super::word::Word;
use super::{EvalError, Interpreter};

/// Read-only kernel argument bytes at a concrete device address.
pub(super) struct KernargBuffer<'a> {
    pub address: u64,
    pub bytes: &'a [u8],
}

impl KernargBuffer<'_> {
    fn contains(&self, address: u64) -> bool {
        address
            .checked_sub(self.address)
            .is_some_and(|offset| offset < self.bytes.len() as u64)
    }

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
                ScalarLoadDst::B32(reg) => self.scalar_load(wave, [reg], *base, *offset),
                ScalarLoadDst::B64(regs) => self.scalar_load(wave, regs, *base, *offset),
                ScalarLoadDst::B128(regs) => self.scalar_load(wave, regs, *base, *offset),
                ScalarLoadDst::B256(regs) => self.scalar_load(wave, regs, *base, *offset),
                ScalarLoadDst::B512(regs) => self.scalar_load(wave, regs, *base, *offset),
            },
            LoweredInstr::MovScalar32 { dst, src } => match *dst {
                ScalarDst::Sgpr(dst) => {
                    let registers = &mut self.waves[wave].registers;
                    let value = match *src {
                        ScalarSrc::Sgpr(reg) => registers.read_sgpr(reg)?,
                        ScalarSrc::Const(bits) => self.arena.int(i64::from(bits)),
                    };
                    registers.write_sgpr(dst, value)
                }
                ScalarDst::Vcc => {
                    let mask = self.read_scalar_word(wave, *src)?;
                    let registers = &mut self.waves[wave].registers;
                    registers.write_vcc_mask(&mut self.arena, mask);
                    Ok(())
                }
            },
            LoweredInstr::MovScalar64 { dst, src } => {
                let value = self.read_scalar64(wave, *src)?;
                let registers = &mut self.waves[wave].registers;
                registers.write_sgpr_pair(&mut self.arena, *dst, value)
            }
            LoweredInstr::ScalarOp32 {
                op,
                dst,
                src0,
                src1,
            } => {
                let a = self.read_scalar_word(wave, *src0)?;
                let b = self.read_scalar_word(wave, *src1)?;
                let (value, scc) = scalar_op32(&self.waves[wave].registers, *op, a, b)?;
                self.write_scalar_word(wave, *dst, value, scc)
            }
            LoweredInstr::ScalarOp64 {
                op,
                dst,
                src0,
                src1,
            } => {
                let a = self.read_scalar64(wave, *src0)?;
                let b = self.read_scalar64(wave, *src1)?;
                let value = scalar_op64(*op, a, b);
                let registers = &mut self.waves[wave].registers;
                registers.write_scc(value != 0);
                registers.write_sgpr_pair(&mut self.arena, *dst, value)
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
                    ScalarShift64::LShrB64 => value >> shift,
                    ScalarShift64::AShrI64 => ((value as i64) >> shift) as u64,
                };
                let registers = &mut self.waves[wave].registers;
                registers.write_scc(value != 0);
                registers.write_sgpr_pair(&mut self.arena, *dst, value)
            }
            LoweredInstr::ScalarCmp { op, src0, src1 } => {
                let a = self.read_scalar_word(wave, *src0)?;
                let b = self.read_scalar_word(wave, *src1)?;
                let (signed_a, signed_b) = (a as i32, b as i32);
                let scc = match op {
                    ScalarCmpOp::LtI32 => signed_a < signed_b,
                    ScalarCmpOp::EqI32 | ScalarCmpOp::EqU32 => a == b,
                    ScalarCmpOp::LeI32 => signed_a <= signed_b,
                    ScalarCmpOp::GtI32 => signed_a > signed_b,
                    ScalarCmpOp::LgI32 | ScalarCmpOp::LgU32 => a != b,
                    ScalarCmpOp::GeI32 => signed_a >= signed_b,
                    ScalarCmpOp::LtU32 => a < b,
                    ScalarCmpOp::LeU32 => a <= b,
                    ScalarCmpOp::GtU32 => a > b,
                    ScalarCmpOp::GeU32 => a >= b,
                    ScalarCmpOp::BitCmp0B32 => (a >> (b & 31)) & 1 == 0,
                    ScalarCmpOp::BitCmp1B32 => (a >> (b & 31)) & 1 == 1,
                };
                self.waves[wave].registers.write_scc(scc);
                Ok(())
            }
            LoweredInstr::ScalarCmp64 { op, src0, src1 } => {
                let a = self.read_scalar64(wave, *src0)?;
                let b = self.read_scalar64(wave, *src1)?;
                let scc = match op {
                    ScalarCmp64Op::EqU64 => a == b,
                    ScalarCmp64Op::LgU64 => a != b,
                };
                self.waves[wave].registers.write_scc(scc);
                Ok(())
            }
            LoweredInstr::BitCmpScalar64 {
                src,
                index,
                expected,
            } => {
                let value = self.read_scalar64(wave, *src)?;
                let index = self.read_scalar_word(wave, *index)? & 63;
                let bit = (value >> index) & 1 == 1;
                self.waves[wave].registers.write_scc(bit == *expected);
                Ok(())
            }
            LoweredInstr::ReadFirstLane { dst, src } => {
                // Every lane of a wave is active, so the lowest active lane is lane 0.
                let registers = &mut self.waves[wave].registers;
                let value = registers.read_vgpr(0, *src)?;
                registers.write_sgpr(*dst, value)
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
            LoweredInstr::GlobalInv => {
                // One more entry for `s_wait_loadcnt` to count, with no register to complete.
                self.waves[wave].load_in_flight.push_back(Vec::new());
                Ok(())
            }
            LoweredInstr::Clause
            | LoweredInstr::DelayAlu
            | LoweredInstr::WaitAlu
            | LoweredInstr::Nop => Ok(()),
            _ => Err(EvalError::UnsupportedInstruction),
        }
    }

    fn read_scalar_word(&self, wave: WaveId, src: ScalarSrc) -> Result<u32, EvalError> {
        match src {
            ScalarSrc::Sgpr(reg) => self.waves[wave].registers.read_sgpr_word(&self.arena, reg),
            ScalarSrc::Const(bits) => Ok(bits),
        }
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

    /// Load `N` words from kernel arguments or global inputs into `dst`, pending until a wait.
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

        // Argument words are concrete; global inputs keep their symbolic array identities.
        let values = if self.kernarg.contains(address) {
            self.kernarg
                .load_dwords::<N>(address)?
                .map(|word| self.arena.int(i64::from(word)))
        } else {
            // Scalar registers hold single values, so a bf16 input is not loaded into one.
            let mut load = |address: u64| match self.global.load_dword(address, &mut self.arena)? {
                Word::Value(value) => Ok(value),
                Word::Bf16 { .. } => Err(EvalError::GlobalRead { address }),
            };
            let first = load(address)?;
            let mut values = [first; N];
            for (i, value) in values.iter_mut().enumerate().skip(1) {
                *value = load(address + 4 * i as u64)?;
            }
            values
        };
        registers.start_scalar_load(dst, values)?;

        self.waves[wave].km_in_flight.push_back(dst.to_vec());
        Ok(())
    }
}

/// `a op b` over 64-bit words.
fn scalar_op64(op: ScalarOp64, a: u64, b: u64) -> u64 {
    match op {
        ScalarOp64::AndB64 => a & b,
        ScalarOp64::OrB64 => a | b,
        ScalarOp64::XorB64 => a ^ b,
        ScalarOp64::OrN2B64 => a | !b,
        ScalarOp64::NandB64 => !(a & b),
        ScalarOp64::NorB64 => !(a | b),
        ScalarOp64::XnorB64 => !(a ^ b),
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
        ScalarOp32::LShlAddU32(shift) => {
            let sum = (u64::from(a) << shift) + u64::from(b);
            (sum as u32, Some(sum >> 32 != 0))
        }
        ScalarOp32::AddI32 => {
            let (sum, overflow) = (a as i32).overflowing_add(b as i32);
            (sum as u32, Some(overflow))
        }
        ScalarOp32::SubI32 => {
            let (difference, overflow) = (a as i32).overflowing_sub(b as i32);
            (difference as u32, Some(overflow))
        }
        ScalarOp32::MulI32 => (a.wrapping_mul(b), None),
        ScalarOp32::MulHiI32 => {
            let product = i64::from(a as i32) * i64::from(b as i32);
            ((product >> 32) as u32, None)
        }
        ScalarOp32::SubU32 => (a.wrapping_sub(b), Some(b > a)),
        ScalarOp32::SubbU32 => {
            let borrow = u32::from(registers.read_scc()?);
            let scc = u64::from(b) + u64::from(borrow) > u64::from(a);
            (a.wrapping_sub(b).wrapping_sub(borrow), Some(scc))
        }
        ScalarOp32::MinI32 => {
            let (a, b) = (a as i32, b as i32);
            (a.min(b) as u32, Some(a < b))
        }
        ScalarOp32::MinU32 => (a.min(b), Some(a < b)),
        ScalarOp32::MaxI32 => {
            let (a, b) = (a as i32, b as i32);
            (a.max(b) as u32, Some(a > b))
        }
        ScalarOp32::MaxU32 => (a.max(b), Some(a > b)),
        ScalarOp32::AndB32 => scc_if_nonzero(a & b),
        ScalarOp32::OrB32 => scc_if_nonzero(a | b),
        ScalarOp32::XorB32 => scc_if_nonzero(a ^ b),
        ScalarOp32::AndN2B32 => scc_if_nonzero(a & !b),
        ScalarOp32::OrN2B32 => scc_if_nonzero(a | !b),
        ScalarOp32::NandB32 => scc_if_nonzero(!(a & b)),
        ScalarOp32::NorB32 => scc_if_nonzero(!(a | b)),
        ScalarOp32::XnorB32 => scc_if_nonzero(!(a ^ b)),
        ScalarOp32::LShrB32 => scc_if_nonzero(a >> (b & 31)),
        ScalarOp32::CSelectB32 => (if registers.read_scc()? { a } else { b }, None),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::WorkgroupLaunch;
    use crate::frontend::parse::parse_kernel;
    use crate::ir::{LoweredKernel, Vgpr};
    use crate::lower::lower_kernel;

    const COPY: &str = include_str!("../../../../revolta_pipeline/tests/rdna4/success/copy.s");

    const WAVE: WaveId = WaveId(0);
    const LAUNCH: WorkgroupLaunch = WorkgroupLaunch {
        kernarg_address: 0x1000,
        workgroup_size: (32, 1, 1),
        workgroup_id: (0, 0, 0),
        grid_size: (1, 1, 1),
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
    fn computes_scalar_words_and_scc() {
        let registers = WaveRegisters::default();
        let compute = |op, a, b| scalar_op32(&registers, op, a, b);
        let and = |a, b| compute(ScalarOp32::AndB32, a, b);
        assert_eq!(and(0x0005_0003, 0xffff), Ok((3, Some(true))));
        assert_eq!(and(0x0005_0000, 0xffff), Ok((0, Some(false))));

        let shift = |a, b| compute(ScalarOp32::LShrB32, a, b);
        assert_eq!(shift(0x0005_0003, 16), Ok((5, Some(true))));
        // A shift uses its count's low five bits: 33 shifts by one.
        assert_eq!(shift(0x8000_0000, 33), Ok((0x4000_0000, Some(true))));

        // No instruction has written the SCC a select reads.
        let select = compute(ScalarOp32::CSelectB32, 1, 2);
        assert_eq!(select, Err(EvalError::UninitializedScc));
    }

    #[test]
    fn computes_bitwise_words_and_scc() {
        let registers = WaveRegisters::default();
        let compute = |op, a, b| scalar_op32(&registers, op, a, b);
        let results = [
            (ScalarOp32::OrB32, 0b1110),
            (ScalarOp32::XorB32, 0b0110),
            (ScalarOp32::AndN2B32, 0b0100),
            (ScalarOp32::OrN2B32, !0b0010),
            (ScalarOp32::NandB32, !0b1000),
            (ScalarOp32::NorB32, !0b1110),
            (ScalarOp32::XnorB32, !0b0110),
        ];
        for (op, value) in results {
            assert_eq!(
                compute(op, 0b1100, 0b1010),
                Ok((value, Some(true))),
                "{op:?}"
            );
        }

        // The NOT of all ones is zero, which clears SCC.
        let not = compute(ScalarOp32::XorB32, u32::MAX, u32::MAX);
        assert_eq!(not, Ok((0, Some(false))));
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

        // A product leaves SCC unchanged; the high word of -2^30 * -8 = 2^33 is 2.
        assert_eq!(compute(ScalarOp32::MulI32, 0x10003, -2), (-0x20006, None));
        assert_eq!(compute(ScalarOp32::MulHiI32, -(1 << 30), -8), (2, None));
        assert_eq!(compute(ScalarOp32::MulHiI32, -1, 1), (-1, None));

        // A maximum sets SCC only where its first source is the greater.
        assert_eq!(compute(ScalarOp32::MaxI32, 3, -5), (3, Some(true)));
        assert_eq!(compute(ScalarOp32::MaxI32, -5, 3), (3, Some(false)));
        assert_eq!(compute(ScalarOp32::MaxI32, 3, 3), (3, Some(false)));

        // A shift-and-add's SCC is the carry of the whole sum, a bit shifted out included.
        assert_eq!(compute(ScalarOp32::LShlAddU32(4), 3, 5), (53, Some(false)));
        assert_eq!(compute(ScalarOp32::LShlAddU32(1), min, 0), (0, Some(true)));
        assert_eq!(compute(ScalarOp32::LShlAddU32(2), 1, -1), (3, Some(true)));
    }

    #[test]
    fn computes_borrows_and_unsigned_extremes() {
        let mut registers = WaveRegisters::default();
        let (sub, subb) = (ScalarOp32::SubU32, ScalarOp32::SubbU32);

        // SCC is the borrow out; an unwritten SCC is no borrow to subtract.
        let borrowed = scalar_op32(&registers, sub, 3, 5);
        assert_eq!(borrowed, Ok((u32::MAX - 1, Some(true))));
        let unwritten = scalar_op32(&registers, subb, 3, 5);
        assert_eq!(unwritten, Err(EvalError::UninitializedScc));

        // With the borrow in, 5 - 5 wraps, and u32::MAX + 1 still exceeds u32::MAX.
        registers.write_scc(true);
        let compute = |op, a, b| scalar_op32(&registers, op, a, b).unwrap();
        assert_eq!(compute(subb, 5, 5), (u32::MAX, Some(true)));
        assert_eq!(compute(subb, u32::MAX, u32::MAX), (u32::MAX, Some(true)));
        assert_eq!(compute(subb, 7, 5), (1, Some(false)));

        // -1 is the signed minimum of -1 and 1 and their unsigned maximum; equal sources
        // leave SCC clear.
        let (min_i32, min_u32, max_u32) =
            (ScalarOp32::MinI32, ScalarOp32::MinU32, ScalarOp32::MaxU32);
        assert_eq!(compute(min_i32, u32::MAX, 1), (u32::MAX, Some(true)));
        assert_eq!(compute(min_u32, u32::MAX, 1), (1, Some(false)));
        assert_eq!(compute(max_u32, u32::MAX, 1), (u32::MAX, Some(true)));
        for op in [min_i32, min_u32, max_u32] {
            assert_eq!(compute(op, 4, 4), (4, Some(false)));
        }
    }

    #[test]
    fn a_select_reads_the_scc_of_the_last_instruction_that_wrote_it() {
        let lines = [
            "s_mov_b32 s2, 6",
            "s_cmp_lg_u32 s2, 7",
            "s_cselect_b32 s3, 1, 2",
            "s_and_b32 s4, s2, 1",
            "s_mov_b32 s5, 9",
            "s_cselect_b32 s6, 1, 2",
        ];
        let kernel = lower(&COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", &lines.join("\n\t")));
        let kernarg = kernarg();
        let mut interp = interpreter(&kernel, &LAUNCH, &kernarg);
        for instruction in &kernel.instructions.as_slice()[1..=lines.len()] {
            interp.execute_scalar(WAVE, instruction).unwrap();
        }
        let registers = &interp.waves[WAVE].registers;
        let word = |reg| registers.read_sgpr_word(&interp.arena, Sgpr(reg));

        // 6 differs from 7. `6 & 1` is zero, and the move behind it leaves SCC alone.
        assert_eq!(word(3), Ok(1));
        assert_eq!(word(6), Ok(2));
    }

    #[test]
    fn computes_64_bit_bitwise_words() {
        // The bit patterns 1100 and 1010 in the top and the bottom four bits.
        let (a, b) = (0xc000_0000_0000_000c, 0xa000_0000_0000_000a);
        let results = [
            (ScalarOp64::AndB64, 0x8000_0000_0000_0008),
            (ScalarOp64::OrB64, 0xe000_0000_0000_000e),
            (ScalarOp64::XorB64, 0x6000_0000_0000_0006),
            (ScalarOp64::OrN2B64, !0x2000_0000_0000_0002),
            (ScalarOp64::NandB64, !0x8000_0000_0000_0008),
            (ScalarOp64::NorB64, !0xe000_0000_0000_000e),
            (ScalarOp64::XnorB64, !0x6000_0000_0000_0006),
        ];
        for (op, value) in results {
            assert_eq!(scalar_op64(op, a, b), value, "{op:?}");
        }

        // The NOT of 64 ones is zero.
        assert_eq!(scalar_op64(ScalarOp64::XorB64, u64::MAX, u64::MAX), 0);
    }

    #[test]
    fn compares_signed_and_unsigned_words_and_single_bits() {
        // s2 holds -1, below 1 as a signed word and above it as an unsigned one; s3 holds 1.
        let comparisons = [
            ("s_cmp_lt_i32 s2, s3", 1),
            ("s_cmp_eq_i32 s2, s3", 0),
            ("s_cmp_le_i32 s2, s3", 1),
            ("s_cmp_gt_i32 s2, s3", 0),
            ("s_cmp_lg_i32 s2, s3", 1),
            ("s_cmp_ge_i32 s2, s3", 0),
            ("s_cmp_lt_u32 s2, s3", 0),
            ("s_cmp_eq_u32 s2, s3", 0),
            ("s_cmp_le_u32 s2, s3", 0),
            ("s_cmp_gt_u32 s2, s3", 1),
            ("s_cmp_ge_u32 s2, s3", 1),
            ("s_cmp_eq_i32 s2, s2", 1),
            ("s_cmp_le_u32 s2, s2", 1),
            ("s_cmp_ge_i32 s2, s2", 1),
            ("s_cmp_lt_i32 s2, s2", 0),
            ("s_cmp_gt_u32 s2, s2", 0),
            // A bit index uses its low five bits: bit 32 is bit 0, the set bit of 1.
            ("s_bitcmp1_b32 s3, 32", 1),
            ("s_bitcmp0_b32 s3, 32", 0),
            ("s_bitcmp0_b32 s3, 1", 1),
            ("s_bitcmp1_b32 s2, 31", 1),
        ];
        let mut lines = vec!["s_mov_b32 s2, -1".to_string(), "s_mov_b32 s3, 1".into()];
        for (slot, (comparison, _)) in comparisons.iter().enumerate() {
            lines.push(comparison.to_string());
            lines.push(format!("s_cselect_b32 s{}, 1, 0", 10 + slot));
        }

        let kernel = lower(&COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", &lines.join("\n\t")));
        let kernarg = kernarg();
        let mut interp = interpreter(&kernel, &LAUNCH, &kernarg);
        for instruction in &kernel.instructions.as_slice()[1..=lines.len()] {
            interp.execute_scalar(WAVE, instruction).unwrap();
        }

        let registers = &interp.waves[WAVE].registers;
        for (slot, (comparison, expected)) in comparisons.into_iter().enumerate() {
            let scc = registers.read_sgpr_word(&interp.arena, Sgpr(10 + slot as u8));
            assert_eq!(scc, Ok(expected), "{comparison}");
        }
    }

    #[test]
    fn a_64_bit_or_and_comparison_read_whole_pairs() {
        let lines = [
            "s_mov_b32 s2, 0",
            "s_mov_b32 s3, 1",
            "s_or_b64 s[4:5], s[2:3], 2",
            "s_cselect_b32 s6, 1, 2",
            "s_cmp_eq_u64 s[4:5], s[2:3]",
            "s_cselect_b32 s7, 1, 2",
            "s_or_b64 s[8:9], s[2:3], -1",
        ];
        let kernel = lower(&COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", &lines.join("\n\t")));
        let kernarg = kernarg();
        let mut interp = interpreter(&kernel, &LAUNCH, &kernarg);
        for instruction in &kernel.instructions.as_slice()[1..=lines.len()] {
            interp.execute_scalar(WAVE, instruction).unwrap();
        }
        let registers = &interp.waves[WAVE].registers;
        let word = |reg| registers.read_sgpr_word(&interp.arena, Sgpr(reg));

        // s[2:3] holds 2^32: its OR with 2 is nonzero and differs from it.
        assert_eq!([4, 5, 6, 7].map(word), [Ok(2), Ok(1), Ok(1), Ok(2)]);
        // An inline -1 is 64 ones.
        assert_eq!([8, 9].map(word), [Ok(u32::MAX), Ok(u32::MAX)]);
    }

    #[test]
    fn a_64_bit_inequality_and_bit_comparisons_read_whole_pairs() {
        // s[2:3] holds 2^32, whose one set bit is bit 32; an index of 96 names bit 32 as well.
        let lines = [
            "s_mov_b32 s2, 0",
            "s_mov_b32 s3, 1",
            "s_mov_b32 s4, 96",
            "s_cmp_lg_u64 s[2:3], 0",
            "s_cselect_b32 s6, 1, 2",
            "s_cmp_lg_u64 s[2:3], s[2:3]",
            "s_cselect_b32 s7, 1, 2",
            "s_bitcmp1_b64 s[2:3], s4",
            "s_cselect_b32 s8, 1, 2",
            "s_bitcmp0_b64 s[2:3], 32",
            "s_cselect_b32 s9, 1, 2",
            "s_bitcmp0_b64 s[2:3], 0",
            "s_cselect_b32 s10, 1, 2",
        ];
        let kernel = lower(&COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", &lines.join("\n\t")));
        let kernarg = kernarg();
        let mut interp = interpreter(&kernel, &LAUNCH, &kernarg);
        for instruction in &kernel.instructions.as_slice()[1..=lines.len()] {
            interp.execute_scalar(WAVE, instruction).unwrap();
        }
        let registers = &interp.waves[WAVE].registers;
        let word = |reg| registers.read_sgpr_word(&interp.arena, Sgpr(reg));

        assert_eq!([6, 7].map(word), [Ok(1), Ok(2)]);
        assert_eq!([8, 9, 10].map(word), [Ok(1), Ok(2), Ok(1)]);
    }

    #[test]
    fn a_64_bit_shift_uses_its_counts_low_six_bits() {
        // s[2:3] holds -2^63; a count of 100 shifts by 36.
        let lines = [
            "s_mov_b32 s2, 0",
            "s_mov_b32 s3, 0x80000000",
            "s_mov_b32 s4, 100",
            "s_lshr_b64 s[6:7], s[2:3], s4",
            "s_ashr_i64 s[8:9], s[2:3], s4",
            "s_lshl_b64 s[10:11], s[2:3], 1",
            "s_cselect_b32 s12, 1, 2",
        ];
        let kernel = lower(&COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", &lines.join("\n\t")));
        let kernarg = kernarg();
        let mut interp = interpreter(&kernel, &LAUNCH, &kernarg);
        for instruction in &kernel.instructions.as_slice()[1..=lines.len()] {
            interp.execute_scalar(WAVE, instruction).unwrap();
        }
        let registers = &interp.waves[WAVE].registers;
        let word = |reg| registers.read_sgpr_word(&interp.arena, Sgpr(reg));

        // Bit 63 lands on bit 27; the arithmetic shift fills the bits above it with the sign.
        assert_eq!([6, 7].map(word), [Ok(1 << 27), Ok(0)]);
        assert_eq!([8, 9].map(word), [Ok(0xf800_0000), Ok(u32::MAX)]);
        // The left shift pushes the only set bit out, which clears SCC.
        assert_eq!([10, 11, 12].map(word), [Ok(0), Ok(0), Ok(2)]);
    }

    #[test]
    fn a_scalar_operation_reads_the_workgroups_coordinates() {
        let launch = WorkgroupLaunch {
            workgroup_id: (2, 3, 5),
            grid_size: (3, 4, 6),
            ..LAUNCH
        };
        let lines = "s_lshr_b32 s2, ttmp7, 16\n\ts_and_b32 s3, s2, s9";
        let kernel = lower(&COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", lines));
        let kernarg = kernarg();
        let mut interp = interpreter(&kernel, &launch, &kernarg);
        let instructions = kernel.instructions.as_slice();

        interp.execute_scalar(WAVE, &instructions[1]).unwrap();
        let z = interp.waves[WAVE].registers.read_sgpr(Sgpr(2)).unwrap();
        assert_eq!(interp.arena.as_int_const(z), Some(5));

        // s9 was never written.
        let unwritten = EvalError::UninitializedSgpr(Sgpr(9));
        assert_eq!(
            interp.execute_scalar(WAVE, &instructions[2]),
            Err(unwritten)
        );
    }

    #[test]
    fn a_scalar_move_copies_a_register_or_a_constant() {
        let lines = "s_movk_i32 s2, 0x8000\n\ts_mov_b32 s3, s2\n\ts_mov_b32 s4, s9";
        let kernel = lower(&COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", lines));
        let kernarg = kernarg();
        let mut interp = interpreter(&kernel, &LAUNCH, &kernarg);
        let instructions = kernel.instructions.as_slice();

        interp.execute_scalar(WAVE, &instructions[1]).unwrap();
        interp.execute_scalar(WAVE, &instructions[2]).unwrap();
        let copied = interp.waves[WAVE].registers.read_sgpr(Sgpr(3)).unwrap();
        assert_eq!(interp.arena.as_int_const(copied), Some(0xffff_8000));

        // s9 was never written.
        let unwritten = EvalError::UninitializedSgpr(Sgpr(9));
        assert_eq!(
            interp.execute_scalar(WAVE, &instructions[3]),
            Err(unwritten)
        );
    }

    #[test]
    fn a_64_bit_move_writes_both_words_and_keeps_scc() {
        let lines = [
            "s_mov_b32 s2, 0",
            "s_cmp_eq_u32 s2, s2",
            "s_mov_b64 s[4:5], 0x7fffffff",
            "s_mov_b64 s[6:7], -16",
            "s_mov_b64 s[8:9], s[6:7]",
            "s_cselect_b32 s10, 1, 2",
        ];
        let kernel = lower(&COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", &lines.join("\n\t")));
        let kernarg = kernarg();
        let mut interp = interpreter(&kernel, &LAUNCH, &kernarg);
        for instruction in &kernel.instructions.as_slice()[1..=lines.len()] {
            interp.execute_scalar(WAVE, instruction).unwrap();
        }
        let registers = &interp.waves[WAVE].registers;
        let word = |reg| registers.read_sgpr_word(&interp.arena, Sgpr(reg));

        // A literal zero-extends and an inline integer sign-extends.
        assert_eq!([4, 5].map(word), [Ok(0x7fff_ffff), Ok(0)]);
        assert_eq!([8, 9].map(word), [Ok(0xffff_fff0), Ok(u32::MAX)]);
        // The comparison's SCC is still set after the moves.
        assert_eq!(word(10), Ok(1));
    }

    #[test]
    fn a_move_into_vcc_gives_each_lane_its_bit_of_the_word() {
        let lines = [
            "s_mov_b32 s2, 0x80000005",
            "s_mov_b32 vcc_lo, s2",
            "s_mov_b32 vcc_lo, 0",
            "s_mov_b32 vcc_lo, s9",
        ];
        let kernel = lower(&COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", &lines.join("\n\t")));
        let kernarg = kernarg();
        let mut interp = interpreter(&kernel, &LAUNCH, &kernarg);
        let instructions = kernel.instructions.as_slice();
        for instruction in &instructions[1..=2] {
            interp.execute_scalar(WAVE, instruction).unwrap();
        }
        let registers = &interp.waves[WAVE].registers;
        let bit = |lane| interp.arena.as_bool(registers.read_vcc(lane).unwrap());

        // Bits 0, 2 and 31 of the word are set.
        let set = [true, false, true, false, false, true].map(Some);
        assert_eq!([0, 1, 2, 3, 30, 31].map(bit), set);

        interp.execute_scalar(WAVE, &instructions[3]).unwrap();
        let registers = &interp.waves[WAVE].registers;
        assert_eq!(registers.read_vcc_mask(&interp.arena), Ok(0));

        // A lane mask needs a concrete word, and no instruction has written s9.
        let unwritten = EvalError::UninitializedSgpr(Sgpr(9));
        assert_eq!(
            interp.execute_scalar(WAVE, &instructions[4]),
            Err(unwritten)
        );
    }

    #[test]
    fn each_wave_copies_its_own_first_lane() {
        let launch = WorkgroupLaunch {
            workgroup_size: (64, 1, 1),
            ..LAUNCH
        };
        let lines = "v_readfirstlane_b32 s4, v0\n\tv_readfirstlane_b32 s2, v5";
        let kernel = lower(&COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", lines));
        let kernarg = kernarg();
        let mut interp = interpreter(&kernel, &launch, &kernarg);
        let instructions = kernel.instructions.as_slice();

        // v0 holds the work-item id: lane 0 of the second wave is work-item 32.
        for (wave, first) in [(WaveId(0), 0), (WaveId(1), 32)] {
            interp.execute_scalar(wave, &instructions[1]).unwrap();
            let copied = interp.waves[wave].registers.read_sgpr(Sgpr(4)).unwrap();
            assert_eq!(interp.arena.as_int_const(copied), Some(first));
        }

        let (lane, reg) = (0, Vgpr(5));
        let unwritten = EvalError::UninitializedVgpr { lane, reg };
        assert_eq!(
            interp.execute_scalar(WAVE, &instructions[2]),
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
