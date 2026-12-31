//! Lowering parsed RDNA 4 assembly into typed instructions for symbolic execution.

use std::collections::BTreeMap;
use std::f32::consts::FRAC_1_PI;
use std::fmt;

use id_collections::IdVec;

use crate::frontend::ast::{Instruction, Kernel, Operand, RegFile};
use crate::ir::{
    self, BranchCondition, BufferAddress, BufferImmOffset, BufferLoadDst, BufferStoreSrc,
    DsLoadDst, DsStoreData, DualHalf, GlobalAddress, GlobalLoadDst, GlobalStoreSrc, InstrId,
    LoweredInstr, LoweredKernel, ScalarCmpOp, ScalarLoadDst, ScalarSrc, ScalarSrc64, Sgpr, Vgpr,
    Vop3Src, WordHalf,
};

#[derive(Debug, PartialEq, Eq)]
pub enum LowerError {
    UnsupportedTarget {
        target: String,
    },
    Instruction {
        /// Zero-based index in the parsed kernel body.
        index: usize,
        opcode: String,
        reason: &'static str,
    },
}

impl fmt::Display for LowerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedTarget { target } => write!(f, "unsupported target {target:?}"),
            Self::Instruction {
                index,
                opcode,
                reason,
            } => {
                write!(f, "instruction {index} ({opcode}): {reason}")
            }
        }
    }
}

impl std::error::Error for LowerError {}

/// Lower a parsed kernel into typed instructions, preserving order and launch metadata.
/// Return `LowerError` for unsupported targets, instructions, or operand forms.
pub fn lower_kernel(kernel: &Kernel) -> Result<LoweredKernel, LowerError> {
    if !targets_gfx1201(&kernel.target) {
        return Err(LowerError::UnsupportedTarget {
            target: kernel.target.clone(),
        });
    }
    let instructions = kernel
        .instructions
        .iter()
        .enumerate()
        .map(|(index, instruction)| {
            lower_instruction(instruction, &kernel.labels).map_err(|reason| {
                LowerError::Instruction {
                    index,
                    opcode: instruction.opcode.clone(),
                    reason,
                }
            })
        })
        .collect::<Result<_, _>>()?;
    Ok(LoweredKernel {
        name: kernel.name.clone(),
        target: kernel.target.clone(),
        instructions: IdVec::from_vec(instructions),
        descriptor: kernel.descriptor.clone(),
    })
}

/// Whether an `.amdgcn_target` names gfx1201, with any target features. Clang leaves the
/// triple's environment empty; MLIR-based compilers spell it `unknown`.
pub(crate) fn targets_gfx1201(target: &str) -> bool {
    matches!(
        target.split(':').next(),
        Some("amdgcn-amd-amdhsa--gfx1201" | "amdgcn-amd-amdhsa-unknown-gfx1201")
    )
}

/// Whether an assembly source declares gfx1201 as its `.amdgcn_target`.
pub fn declares_gfx1201(source: &str) -> bool {
    source
        .lines()
        .filter_map(|line| line.trim().strip_prefix(".amdgcn_target"))
        .any(|target| targets_gfx1201(target.trim().trim_matches('"')))
}

/// What lowering reports for an opcode it does not know.
const UNKNOWN_OPCODE: &str = "unsupported instruction";

fn lower_instruction(
    instruction: &Instruction,
    labels: &BTreeMap<String, usize>,
) -> Result<LoweredInstr, &'static str> {
    use LoweredInstr::*;
    if let Some(second) = &instruction.second {
        return lower_dual(instruction, second);
    }
    match (instruction.opcode.as_str(), instruction.operands.as_slice()) {
        ("s_load_b64", [dst, base, offset]) => lower_scalar_load(
            sgprs(dst)
                .map(ScalarLoadDst::B64)
                .ok_or("expected an aligned SGPR destination pair")?,
            base,
            offset,
        ),
        ("s_load_b128", [dst, base, offset]) => lower_scalar_load(
            sgprs(dst)
                .map(ScalarLoadDst::B128)
                .ok_or("expected an aligned four-SGPR destination")?,
            base,
            offset,
        ),
        ("s_mov_b32", [dst, src]) => Ok(MovScalar32 {
            dst: sgpr(dst).ok_or("expected one destination SGPR")?,
            src: scalar_source(src).ok_or("expected an SGPR or a 32-bit constant source")?,
        }),
        ("s_add_co_i32", operands) => lower_scalar_op32(ir::ScalarOp32::AddI32, operands),
        ("s_sub_co_i32", operands) => lower_scalar_op32(ir::ScalarOp32::SubI32, operands),
        ("s_mul_i32", operands) => lower_scalar_op32(ir::ScalarOp32::MulI32, operands),
        ("s_mul_hi_u32", operands) => lower_scalar_op32(ir::ScalarOp32::MulHiU32, operands),
        ("s_min_i32", operands) => lower_scalar_op32(ir::ScalarOp32::MinI32, operands),
        ("s_min_u32", operands) => lower_scalar_op32(ir::ScalarOp32::MinU32, operands),
        ("s_and_b32", operands) => lower_scalar_op32(ir::ScalarOp32::AndB32, operands),
        ("s_xor_b32", operands) => lower_scalar_op32(ir::ScalarOp32::XorB32, operands),
        ("s_lshl_b32", operands) => lower_scalar_op32(ir::ScalarOp32::LShlB32, operands),
        ("s_lshr_b32", operands) => lower_scalar_op32(ir::ScalarOp32::LShrB32, operands),
        ("s_ashr_i32", operands) => lower_scalar_op32(ir::ScalarOp32::AShrI32, operands),
        ("s_bfe_u32", operands) => lower_scalar_op32(ir::ScalarOp32::BfeU32, operands),
        ("s_cselect_b32", operands) => lower_scalar_op32(ir::ScalarOp32::CSelectB32, operands),
        ("s_abs_i32", [dst, src]) => lower_scalar_unary32(ir::ScalarUnaryOp32::AbsI32, dst, src),
        ("s_cvt_f32_u32", [dst, src]) => {
            lower_scalar_unary_f32(ir::ScalarUnaryOpF32::CvtF32U32, dst, src)
        }
        ("s_cvt_u32_f32", [dst, src]) => {
            lower_scalar_unary_f32(ir::ScalarUnaryOpF32::CvtU32F32, dst, src)
        }
        ("v_s_rcp_f32", [dst, src]) => {
            lower_scalar_unary_f32(ir::ScalarUnaryOpF32::RcpF32, dst, src)
        }
        ("s_mul_f32", [dst, src0, src1]) => {
            let (src0, src1) = scalar_sources(src0, src1)?;
            Ok(ScalarMulF32 {
                dst: sgpr(dst).ok_or("expected one destination SGPR")?,
                src0,
                src1,
            })
        }
        ("s_add_nc_u64", [dst, src0, src1]) => {
            let (src0, src1) = scalar_sources64(src0, src1)?;
            Ok(AddScalar64 {
                dst: sgprs(dst).ok_or("expected an aligned SGPR destination pair")?,
                src0,
                src1,
            })
        }
        ("s_lshl_b64", operands) => lower_scalar_shift64(ir::ScalarShift64::LShlB64, operands),
        ("s_cmp_lg_u32", operands) => lower_scalar_cmp(ir::ScalarCmpOp::LgU32, operands),
        ("s_cmp_ge_u32", operands) => lower_scalar_cmp(ir::ScalarCmpOp::GeU32, operands),
        ("s_cbranch_scc1", [target]) => Ok(CondBranch {
            condition: BranchCondition::Scc1,
            target: branch_target(target, labels)?,
        }),
        ("v_and_b32_e32", operands) => lower_bin_op(ir::BinOp::And32, operands),
        ("v_or_b32_e32", operands) => lower_bin_op(ir::BinOp::Or32, operands),
        ("v_xor_b32_e32", operands) => lower_bin_op(ir::BinOp::Xor32, operands),
        ("v_lshlrev_b32_e32", operands) => lower_bin_op(ir::BinOp::LShlRev32, operands),
        ("v_lshrrev_b32_e32", operands) => lower_bin_op(ir::BinOp::LShrRev32, operands),
        ("v_add_nc_u32_e32", operands) => lower_bin_op(ir::BinOp::AddU32, operands),
        ("v_mov_b32_e32", operands) => lower_unary_op(ir::UnaryOp::Mov32, operands),
        ("v_cvt_f16_f32_e32", [dst, src]) => {
            let (dst, half) =
                vgpr_half(dst).ok_or("expected the low or high half of a VGPR below v128")?;
            Ok(CvtF16F32 {
                dst,
                half,
                src: vgpr(src).ok_or("expected one source VGPR")?,
            })
        }
        ("v_lshl_or_b32", operands) => lower_ternary_op(ir::TernaryOp::LShlOr32, operands),
        ("v_and_or_b32", operands) => lower_ternary_op(ir::TernaryOp::AndOr32, operands),
        ("v_bfe_i32", operands) => lower_ternary_op(ir::TernaryOp::BfeI32, operands),
        ("v_wmma_f32_16x16x16_f16", [dst, src_a, src_b, src_c]) => {
            let dst = vgprs(dst).ok_or("expected an eight-VGPR destination")?;
            let src_a = vgprs(src_a).ok_or("expected a four-VGPR A source")?;
            let src_b = vgprs(src_b).ok_or("expected a four-VGPR B source")?;
            Ok(Wmma16x16x16F16 {
                dst,
                src_a: wmma_src(dst, src_a)?,
                src_b: wmma_src(dst, src_b)?,
                src_c: wmma_src_c(dst, src_c)?,
            })
        }
        ("global_load_b32", [dst, vaddr, saddr]) => Ok(GlobalLoad {
            dst: GlobalLoadDst::B32(vgpr(dst).ok_or("expected one destination VGPR")?),
            address: global_address(vaddr, saddr)?,
        }),
        ("global_store_b32", [vaddr, src, saddr]) => Ok(GlobalStore {
            src: GlobalStoreSrc::B32(vgpr(src).ok_or("expected one source VGPR")?),
            address: global_address(vaddr, saddr)?,
        }),
        ("buffer_store_b128", [src, vaddr, rsrc, soffset, modifiers @ ..]) => Ok(BufferStore {
            src: BufferStoreSrc::B128(vgprs(src).ok_or("expected a four-VGPR source")?),
            address: buffer_address(vaddr, rsrc, soffset, modifiers)?,
        }),
        ("buffer_load_b128", [dst, vaddr, rsrc, soffset, modifiers @ ..]) => Ok(BufferLoad {
            dst: BufferLoadDst::B128(vgprs(dst).ok_or("expected a four-VGPR destination")?),
            address: buffer_address(vaddr, rsrc, soffset, modifiers)?,
        }),
        ("ds_store_b128", [addr, data, offset @ ..]) => Ok(DsStore {
            addr: vgpr(addr).ok_or("expected one address VGPR")?,
            offset: lds_offset(offset)?,
            data: DsStoreData::B128(vgprs(data).ok_or("expected a four-VGPR data source")?),
        }),
        ("ds_load_b128", [dst, addr, offset @ ..]) => Ok(DsLoad {
            dst: DsLoadDst::B128(vgprs(dst).ok_or("expected a four-VGPR destination")?),
            addr: vgpr(addr).ok_or("expected one address VGPR")?,
            offset: lds_offset(offset)?,
        }),
        // RDNA 4's S_WAIT_LOADCNT and S_WAIT_DSCNT read SIMM16[5:0], S_WAIT_KMCNT SIMM16[4:0].
        ("s_wait_loadcnt", [count]) => Ok(WaitCnt {
            loadcnt: Some(wait_count(count, 63)?),
            dscnt: None,
            kmcnt: None,
        }),
        ("s_wait_dscnt", [count]) => Ok(WaitCnt {
            loadcnt: None,
            dscnt: Some(wait_count(count, 63)?),
            kmcnt: None,
        }),
        ("s_wait_kmcnt", [count]) => Ok(WaitCnt {
            loadcnt: None,
            dscnt: None,
            kmcnt: Some(wait_count(count, 31)?),
        }),
        // RDNA 4's S_CLAUSE holds the clause's length less one in SIMM16[5:0]. Grouping the
        // memory instructions behind it changes no modeled state.
        ("s_clause", [length]) => {
            immediate(length, 63).ok_or("expected a clause length from 0 to 63")?;
            Ok(Nop)
        }
        ("s_barrier_signal", [Operand::Imm(-1)]) => Ok(BarrierSignal),
        ("s_barrier_wait", [Operand::Imm(-1)]) => Ok(BarrierWait),
        ("s_barrier_signal" | "s_barrier_wait", [_]) => Err("expected the workgroup barrier, -1"),
        // A delay hint names a dependency between ALU instructions and an ALU wait waits out a
        // hazard: neither changes modeled state.
        ("s_delay_alu" | "s_wait_alu", []) => Ok(Nop),
        ("s_nop", [wait_states]) => {
            immediate(wait_states, 15).ok_or("expected a wait count from 0 to 15")?;
            Ok(Nop)
        }
        ("s_sendmsg", [Operand::DeallocVgprs]) => Ok(DeallocVgprs),
        ("s_sendmsg", [_]) => Err("expected sendmsg(MSG_DEALLOC_VGPRS)"),
        ("s_endpgm", []) => Ok(EndPgm),
        (
            "s_load_b64"
            | "s_load_b128"
            | "s_mov_b32"
            | "s_abs_i32"
            | "s_cvt_f32_u32"
            | "s_cvt_u32_f32"
            | "v_s_rcp_f32"
            | "s_mul_f32"
            | "s_add_nc_u64"
            | "s_cbranch_scc1"
            | "global_load_b32"
            | "global_store_b32"
            | "buffer_store_b128"
            | "buffer_load_b128"
            | "v_wmma_f32_16x16x16_f16"
            | "v_cvt_f16_f32_e32"
            | "ds_store_b128"
            | "ds_load_b128"
            | "s_wait_loadcnt"
            | "s_wait_dscnt"
            | "s_wait_kmcnt"
            | "s_barrier_signal"
            | "s_barrier_wait"
            | "s_clause"
            | "s_nop"
            | "s_sendmsg"
            | "s_endpgm",
            _,
        ) => Err("unsupported operand count"),
        _ => Err(UNKNOWN_OPCODE),
    }
}

fn lower_scalar_load(
    dst: ScalarLoadDst,
    base: &Operand,
    offset: &Operand,
) -> Result<LoweredInstr, &'static str> {
    Ok(LoweredInstr::ScalarLoad {
        dst,
        base: sgprs(base).ok_or("expected an aligned SGPR base pair")?,
        // RDNA 4's SMEM IOFFSET is a signed 24-bit field.
        offset: immediate(offset, 0x7fffff).ok_or("expected a nonnegative 23-bit byte offset")?,
    })
}

/// Each source is a register or a constant.
fn lower_scalar_op32(
    op: ir::ScalarOp32,
    operands: &[Operand],
) -> Result<LoweredInstr, &'static str> {
    let [dst, src0, src1] = operands else {
        return Err("unsupported operand count");
    };
    let (src0, src1) = scalar_sources(src0, src1)?;
    Ok(LoweredInstr::ScalarOp32 {
        op,
        dst: sgpr(dst).ok_or("expected one destination SGPR")?,
        src0,
        src1,
    })
}

fn lower_scalar_unary32(
    op: ir::ScalarUnaryOp32,
    dst: &Operand,
    src: &Operand,
) -> Result<LoweredInstr, &'static str> {
    Ok(LoweredInstr::ScalarUnary32 {
        op,
        dst: sgpr(dst).ok_or("expected one destination SGPR")?,
        src: scalar_source(src).ok_or("expected an SGPR or a 32-bit constant source")?,
    })
}

fn lower_scalar_unary_f32(
    op: ir::ScalarUnaryOpF32,
    dst: &Operand,
    src: &Operand,
) -> Result<LoweredInstr, &'static str> {
    Ok(LoweredInstr::ScalarUnaryF32 {
        op,
        dst: sgpr(dst).ok_or("expected one destination SGPR")?,
        src: scalar_source(src).ok_or("expected an SGPR or a 32-bit constant source")?,
    })
}

fn branch_target(
    operand: &Operand,
    labels: &BTreeMap<String, usize>,
) -> Result<InstrId, &'static str> {
    let Operand::Label(label) = operand else {
        return Err("expected a label");
    };
    let index = labels.get(label).ok_or("undefined label")?;
    Ok(InstrId(
        u32::try_from(*index).map_err(|_| "label beyond 2^32 instructions")?,
    ))
}

fn lower_scalar_shift64(
    op: ir::ScalarShift64,
    operands: &[Operand],
) -> Result<LoweredInstr, &'static str> {
    let [dst, src, shift] = operands else {
        return Err("unsupported operand count");
    };
    let (src, shift) = scalar_source64_and_word(src, shift)?;
    Ok(LoweredInstr::ShiftScalar64 {
        op,
        dst: sgprs(dst).ok_or("expected an aligned SGPR destination pair")?,
        src,
        shift,
    })
}

fn lower_scalar_cmp(op: ScalarCmpOp, operands: &[Operand]) -> Result<LoweredInstr, &'static str> {
    let [src0, src1] = operands else {
        return Err("unsupported operand count");
    };
    let (src0, src1) = scalar_sources(src0, src1)?;
    Ok(LoweredInstr::ScalarCmp { op, src0, src1 })
}

/// A SOP2 or SOPC encoding holds at most one 32-bit literal.
fn scalar_sources(src0: &Operand, src1: &Operand) -> Result<(ScalarSrc, ScalarSrc), &'static str> {
    let src0 = scalar_source(src0).ok_or("expected an SGPR or a 32-bit constant first source")?;
    let src1 = scalar_source(src1).ok_or("expected an SGPR or a 32-bit constant second source")?;
    let literal = |src: ScalarSrc| matches!(src, ScalarSrc::Const(bits) if !is_inline(bits));
    if literal(src0) && literal(src1) && src0 != src1 {
        return Err("expected at most one 32-bit literal");
    }
    Ok((src0, src1))
}

/// Whether a 32-bit operand is one of RDNA 4's inline integer or float constants.
fn is_inline(bits: u32) -> bool {
    let integer = bits as i32;
    (-16..=64).contains(&integer)
        || [0.5f32, -0.5, 1.0, -1.0, 2.0, -2.0, 4.0, -4.0]
            .iter()
            .any(|value| value.to_bits() == bits)
        || bits == (FRAC_1_PI / 2.0).to_bits()
}

fn scalar_source(operand: &Operand) -> Option<ScalarSrc> {
    word(operand)
        .map(ScalarSrc::Const)
        .or_else(|| scalar_register(operand).map(ScalarSrc::Sgpr))
}

/// Supported 64-bit sources are register pairs and constants. Inline integers sign-extend,
/// and a literal must have a clear sign bit, so zero and sign extension agree.
fn scalar_source64(operand: &Operand) -> Result<ScalarSrc64, &'static str> {
    match operand {
        Operand::Imm(value) if (-16..=i64::from(i32::MAX)).contains(value) => {
            Ok(ScalarSrc64::Const(*value as u64))
        }
        _ => sgprs(operand)
            .map(ScalarSrc64::Sgprs)
            .ok_or("expected an SGPR pair or a constant with a defined 64-bit extension"),
    }
}

/// Whether a 64-bit source is a constant that only a literal can encode.
fn is_literal64(src: ScalarSrc64) -> bool {
    matches!(src, ScalarSrc64::Const(bits) if !(-16..=64).contains(&(bits as i64)))
}

/// A SOP2 or SOPC encoding holds at most one 32-bit literal.
fn scalar_sources64(
    src0: &Operand,
    src1: &Operand,
) -> Result<(ScalarSrc64, ScalarSrc64), &'static str> {
    let src0 = scalar_source64(src0)?;
    let src1 = scalar_source64(src1)?;
    if is_literal64(src0) && is_literal64(src1) && src0 != src1 {
        return Err("expected at most one 32-bit literal");
    }
    Ok((src0, src1))
}

/// A 64-bit source and a 32-bit count or index, which share the one 32-bit literal.
fn scalar_source64_and_word(
    src: &Operand,
    word: &Operand,
) -> Result<(ScalarSrc64, ScalarSrc), &'static str> {
    let src = scalar_source64(src)?;
    let word = scalar_source(word).ok_or("expected an SGPR or a 32-bit constant count or index")?;
    if let (ScalarSrc64::Const(wide), ScalarSrc::Const(bits)) = (src, word)
        && is_literal64(src)
        && !is_inline(bits)
        && wide != u64::from(bits)
    {
        return Err("expected at most one 32-bit literal");
    }
    Ok((src, word))
}

/// Each source is a register or a constant.
fn lower_bin_op(op: ir::BinOp, operands: &[Operand]) -> Result<LoweredInstr, &'static str> {
    let (dst, src0, src1) = bin_operands(operands)?;
    Ok(LoweredInstr::BinOp {
        op,
        dst,
        src0,
        src1,
    })
}

fn bin_operands(operands: &[Operand]) -> Result<(Vgpr, Vop3Src, Vop3Src), &'static str> {
    let [dst, src0, src1] = operands else {
        return Err("unsupported operand count");
    };
    Ok((
        vgpr(dst).ok_or("expected one destination VGPR")?,
        vop3_src(src0).ok_or("expected a VGPR, an SGPR or a constant first source")?,
        vop3_src(src1).ok_or("expected a VGPR, an SGPR or a constant second source")?,
    ))
}

/// The encoding takes one even and one odd destination, so the two writes never meet.
fn lower_dual(first: &Instruction, second: &Instruction) -> Result<LoweredInstr, &'static str> {
    let halves = [lower_dual_half(first)?, lower_dual_half(second)?];
    if halves[0].dst().0 % 2 == halves[1].dst().0 % 2 {
        return Err("one dst register must be even and the other odd");
    }
    Ok(LoweredInstr::Dual { halves })
}

/// A half of a dual instruction takes the operands of the single instruction it stands for.
fn lower_dual_half(half: &Instruction) -> Result<DualHalf, &'static str> {
    let bin = |op| {
        let (dst, src0, src1) = bin_operands(&half.operands)?;
        Ok(DualHalf::Bin {
            op,
            dst,
            src0,
            src1,
        })
    };
    match half.opcode.as_str() {
        "v_dual_mov_b32" => {
            let (dst, src) = unary_operands(&half.operands)?;
            let op = ir::UnaryOp::Mov32;
            Ok(DualHalf::Unary { op, dst, src })
        }
        "v_dual_and_b32" => bin(ir::BinOp::And32),
        "v_dual_lshlrev_b32" => bin(ir::BinOp::LShlRev32),
        "v_dual_add_nc_u32" => bin(ir::BinOp::AddU32),
        _ => Err(UNKNOWN_OPCODE),
    }
}

fn lower_unary_op(op: ir::UnaryOp, operands: &[Operand]) -> Result<LoweredInstr, &'static str> {
    let (dst, src) = unary_operands(operands)?;
    Ok(LoweredInstr::UnaryOp { op, dst, src })
}

fn unary_operands(operands: &[Operand]) -> Result<(Vgpr, Vop3Src), &'static str> {
    let [dst, src] = operands else {
        return Err("unsupported operand count");
    };
    Ok((
        vgpr(dst).ok_or("expected one destination VGPR")?,
        vop3_src(src).ok_or("expected a VGPR, an SGPR or a 32-bit constant source")?,
    ))
}

/// From GFX10 on, a VOP3 source is a register, an inline constant or a 32-bit literal.
fn lower_ternary_op(op: ir::TernaryOp, operands: &[Operand]) -> Result<LoweredInstr, &'static str> {
    let [dst, src0, src1, src2] = operands else {
        return Err("unsupported operand count");
    };
    let srcs = [
        vop3_src(src0).ok_or("expected a VGPR, an SGPR or a constant first source")?,
        vop3_src(src1).ok_or("expected a VGPR, an SGPR or a constant second source")?,
        vop3_src(src2).ok_or("expected a VGPR, an SGPR or a constant third source")?,
    ];
    Ok(LoweredInstr::TernaryOp {
        op,
        dst: vgpr(dst).ok_or("expected one destination VGPR")?,
        srcs,
    })
}

fn global_address(vaddr: &Operand, saddr: &Operand) -> Result<GlobalAddress, &'static str> {
    Ok(GlobalAddress {
        vaddr: vgpr(vaddr).ok_or("expected one address VGPR")?,
        saddr: sgprs(saddr).ok_or("expected an aligned SGPR base pair")?,
    })
}

/// Only the raw form with a per-lane offset is supported: a VGPR with `offen`, the `null`
/// scalar offset, and an optional 23-bit immediate (LLVM's `isLegalMUBUFImmOffset`).
fn buffer_address(
    vaddr: &Operand,
    rsrc: &Operand,
    soffset: &Operand,
    modifiers: &[Operand],
) -> Result<BufferAddress, &'static str> {
    let Operand::Null = soffset else {
        return Err("expected the null scalar offset");
    };

    let imm_offset = match modifiers {
        [Operand::Offen] => BufferImmOffset::ZERO,
        [Operand::Offen, Operand::Offset(imm)] => {
            BufferImmOffset::new(*imm).ok_or("expected an unsigned 23-bit byte offset")?
        }
        _ => return Err("expected a VGPR with offen and an optional byte offset"),
    };

    Ok(BufferAddress {
        vgpr_offset: vgpr(vaddr).ok_or("expected one offset VGPR")?,
        rsrc: sgprs(rsrc).ok_or("expected an aligned four-SGPR buffer resource")?,
        imm_offset,
    })
}

fn lds_offset(modifiers: &[Operand]) -> Result<u16, &'static str> {
    match modifiers {
        [] => Ok(0),
        [Operand::Offset(offset)] => {
            u16::try_from(*offset).map_err(|_| "expected an unsigned 16-bit byte offset")
        }
        _ => Err("unsupported operand count"),
    }
}

fn wait_count(operand: &Operand, max: u32) -> Result<u8, &'static str> {
    immediate(operand, max)
        .map(|count| count as u8)
        .ok_or("unsupported wait counter or value")
}

/// RDNA 4 has SGPRs s0 to s105; a 64-bit tuple starts at an even register and a wider one at a
/// multiple of four.
fn sgprs<const N: usize>(operand: &Operand) -> Option<[Sgpr; N]> {
    let Operand::Reg {
        file: RegFile::Scalar,
        first,
        last,
    } = operand
    else {
        return None;
    };
    let alignment = N.min(4) as u32;
    if last.checked_sub(*first)? != N as u32 - 1 || *first % alignment != 0 || *last > 105 {
        return None;
    }
    Some(std::array::from_fn(|i| Sgpr((*first + i as u32) as u8)))
}

fn sgpr(operand: &Operand) -> Option<Sgpr> {
    sgprs(operand).map(|[reg]| reg)
}

fn vgpr(operand: &Operand) -> Option<Vgpr> {
    match *operand {
        Operand::Reg {
            file: RegFile::Vector,
            first,
            last,
        } if first == last => u8::try_from(first).ok().map(Vgpr),
        _ => None,
    }
}

/// A 16-bit register of a VOP1 encoding: either half of v0 to v127.
fn vgpr_half(operand: &Operand) -> Option<(Vgpr, WordHalf)> {
    let (index, half) = match *operand {
        Operand::LowHalf(index) => (index, WordHalf::Low),
        Operand::HighHalf(index) => (index, WordHalf::High),
        _ => return None,
    };
    let index = u8::try_from(index).ok().filter(|index| *index < 128)?;
    Some((Vgpr(index), half))
}

/// A matrix multiply's result is early-clobbered (LLVM's `WMMAInstGFX12`), so an A or B source
/// must not overlap it.
fn wmma_src(dst: [Vgpr; 8], src: [Vgpr; 4]) -> Result<[Vgpr; 4], &'static str> {
    if src.iter().any(|reg| dst.contains(reg)) {
        return Err("expected A and B sources that do not overlap the destination");
    }
    Ok(src)
}

/// The accumulator of an early-clobbered result must be the destination itself or not overlap
/// it.
fn wmma_src_c(dst: [Vgpr; 8], operand: &Operand) -> Result<[Vgpr; 8], &'static str> {
    let src: [Vgpr; 8] = vgprs(operand).ok_or("expected an eight-VGPR accumulator")?;
    if src != dst && src.iter().any(|reg| dst.contains(reg)) {
        return Err("expected the accumulator to be the destination or not overlap it");
    }
    Ok(src)
}

/// The registers of an `N`-VGPR operand. gfx1201 lets a VGPR tuple start at any register.
fn vgprs<const N: usize>(operand: &Operand) -> Option<[Vgpr; N]> {
    let Operand::Reg {
        file: RegFile::Vector,
        first,
        last,
    } = *operand
    else {
        return None;
    };
    let first = u8::try_from(first).ok()?;
    let last = u8::try_from(last).ok()?;

    let count = usize::from(last.checked_sub(first)?) + 1;
    (count == N).then(|| std::array::from_fn(|i| Vgpr(first + i as u8)))
}

fn vop3_src(operand: &Operand) -> Option<Vop3Src> {
    word(operand)
        .map(Vop3Src::Inline)
        .or_else(|| vgpr(operand).map(Vop3Src::Vgpr))
        .or_else(|| scalar_register(operand).map(Vop3Src::Sgpr))
}

/// A scalar register an instruction reads: an SGPR, ttmp8 or ttmp9.
fn scalar_register(operand: &Operand) -> Option<Sgpr> {
    match operand {
        Operand::Ttmp(8) => Some(Sgpr::TTMP8),
        Operand::Ttmp(9) => Some(Sgpr::TTMP9),
        _ => sgpr(operand),
    }
}

/// A 32-bit literal is its bits; a negative one is an inline constant in two's complement.
fn word(operand: &Operand) -> Option<u32> {
    match operand {
        Operand::Imm(value) if (i64::from(i32::MIN)..=i64::from(u32::MAX)).contains(value) => {
            Some(*value as u32)
        }
        _ => None,
    }
}

fn immediate(operand: &Operand, max: u32) -> Option<u32> {
    match operand {
        Operand::Imm(value) if (0..=i64::from(max)).contains(value) => Some(*value as u32),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::parse::parse_kernel;
    use LoweredInstr::*;

    const COPY: &str = include_str!("../../../../revolta_pipeline/tests/rdna4/success/copy.s");

    fn lower(source: &str) -> Result<LoweredKernel, LowerError> {
        lower_kernel(&parse_kernel(source, "copy").unwrap())
    }

    fn instruction_error(source: &str) -> (usize, String, &'static str) {
        match lower(source).unwrap_err() {
            LowerError::Instruction {
                index,
                opcode,
                reason,
            } => (index, opcode, reason),
            error => panic!("expected an instruction error, found {error}"),
        }
    }

    #[test]
    fn lowers_the_compiled_copy_kernel() {
        let kernel = lower(COPY).unwrap();
        let pointers = [Sgpr(0), Sgpr(1)];

        assert_eq!(
            kernel.instructions.as_slice(),
            [
                ScalarLoad {
                    dst: ScalarLoadDst::B128([Sgpr(0), Sgpr(1), Sgpr(2), Sgpr(3)]),
                    base: pointers,
                    offset: 0,
                },
                BinOp {
                    op: ir::BinOp::LShlRev32,
                    dst: Vgpr(0),
                    src0: Vop3Src::Inline(2),
                    src1: Vop3Src::Vgpr(Vgpr(0)),
                },
                WaitCnt {
                    loadcnt: None,
                    dscnt: None,
                    kmcnt: Some(0),
                },
                GlobalLoad {
                    dst: GlobalLoadDst::B32(Vgpr(1)),
                    address: GlobalAddress {
                        vaddr: Vgpr(0),
                        saddr: pointers,
                    },
                },
                WaitCnt {
                    loadcnt: Some(0),
                    dscnt: None,
                    kmcnt: None,
                },
                GlobalStore {
                    src: GlobalStoreSrc::B32(Vgpr(1)),
                    address: GlobalAddress {
                        vaddr: Vgpr(0),
                        saddr: [Sgpr(2), Sgpr(3)],
                    },
                },
                EndPgm,
            ]
        );
    }

    #[test]
    fn rejects_other_targets() {
        let gfx950 = COPY.replace("gfx1201", "gfx950");
        assert!(declares_gfx1201(COPY));
        assert!(!declares_gfx1201(&gfx950));

        assert_eq!(
            lower(&gfx950).unwrap_err(),
            LowerError::UnsupportedTarget {
                target: "amdgcn-amd-amdhsa--gfx950".into()
            }
        );
    }

    #[test]
    fn rejects_what_it_cannot_lower() {
        let with = |from: &str, to: &str| COPY.replace(from, to);

        assert_eq!(
            instruction_error(&with("s_wait_loadcnt 0x0", "s_wait_storecnt 0x0")),
            (4, "s_wait_storecnt".into(), "unsupported instruction")
        );
        assert_eq!(
            instruction_error(&with("s_wait_kmcnt 0x0", "s_wait_kmcnt 0x20")),
            (
                2,
                "s_wait_kmcnt".into(),
                "unsupported wait counter or value"
            )
        );
        assert_eq!(
            instruction_error(&with("s_wait_kmcnt 0x0", "s_clause 0x40")),
            (
                2,
                "s_clause".into(),
                "expected a clause length from 0 to 63"
            )
        );
        assert_eq!(
            instruction_error(&with("s_wait_kmcnt 0x0", "s_nop 16")),
            (2, "s_nop".into(), "expected a wait count from 0 to 15")
        );
        assert_eq!(
            instruction_error(&with("s_load_b128 s[0:3]", "s_load_b128 s[1:4]")),
            (
                0,
                "s_load_b128".into(),
                "expected an aligned four-SGPR destination"
            )
        );
        assert_eq!(
            instruction_error(&with("global_load_b32 v1, v0", "global_load_b32 v1")),
            (3, "global_load_b32".into(), "unsupported operand count")
        );
    }

    #[test]
    fn lowers_a_conversion_into_a_register_half() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let lowered = |line: &str| lower(&with(line)).unwrap().instructions.as_slice()[1].clone();
        let into = |dst, half, src| CvtF16F32 {
            dst: Vgpr(dst),
            half,
            src: Vgpr(src),
        };

        let low = into(8, ir::WordHalf::Low, 8);
        assert_eq!(lowered("v_cvt_f16_f32_e32 v8.l, v8"), low);
        let high = into(8, ir::WordHalf::High, 9);
        assert_eq!(lowered("v_cvt_f16_f32_e32 v8.h, v9"), high);

        // The encoding addresses the halves of v0 to v127 only.
        let reason = "expected the low or high half of a VGPR below v128";
        let beyond = instruction_error(&with("v_cvt_f16_f32_e32 v128.l, v9"));
        assert_eq!(beyond, (1, "v_cvt_f16_f32_e32".into(), reason));
        let whole = instruction_error(&with("v_cvt_f16_f32_e32 v8, v9"));
        assert_eq!(whole, (1, "v_cvt_f16_f32_e32".into(), reason));
    }

    #[test]
    fn lowers_a_vector_add() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);

        let kernel = lower(&with("v_add_nc_u32_e32 v128, 0x10, v161")).unwrap();
        let add = BinOp {
            op: ir::BinOp::AddU32,
            dst: Vgpr(128),
            src0: Vop3Src::Inline(0x10),
            src1: Vop3Src::Vgpr(Vgpr(161)),
        };
        assert_eq!(kernel.instructions.as_slice()[1], add);
    }

    #[test]
    fn lowers_the_vector_bitwise_operations_and_a_right_shift() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let op = |line: &str| match &lower(&with(line)).unwrap().instructions.as_slice()[1] {
            BinOp { op, .. } => *op,
            other => panic!("expected a vector operation of two sources, not {other:?}"),
        };

        assert_eq!(op("v_and_b32_e32 v1, 24, v0"), ir::BinOp::And32);
        assert_eq!(op("v_or_b32_e32 v162, 16, v161"), ir::BinOp::Or32);
        assert_eq!(op("v_xor_b32_e32 v0, v0, v5"), ir::BinOp::Xor32);
        assert_eq!(op("v_lshrrev_b32_e32 v161, 1, v4"), ir::BinOp::LShrRev32);
    }

    #[test]
    fn lowers_a_vector_move() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let lowered = |line: &str| lower(&with(line)).unwrap().instructions.as_slice()[1].clone();
        let to = |dst, src| UnaryOp {
            op: ir::UnaryOp::Mov32,
            dst: Vgpr(dst),
            src,
        };

        assert_eq!(lowered("v_mov_b32_e32 v8, 0"), to(8, Vop3Src::Inline(0)));
        let copy = to(15, Vop3Src::Vgpr(Vgpr(8)));
        assert_eq!(lowered("v_mov_b32_e32 v15, v8"), copy);

        let two_sources = instruction_error(&with("v_mov_b32_e32 v15, v8, v9"));
        let count = "unsupported operand count";
        assert_eq!(two_sources, (1, "v_mov_b32_e32".into(), count));
    }

    #[test]
    fn lowers_a_128_bit_buffer_load() {
        let with = |line: &str| COPY.replace("global_load_b32 v1, v0, s[0:1]", line);
        let lowered = |line: &str| lower(&with(line)).unwrap().instructions.as_slice()[3].clone();
        let load = |offset| BufferLoad {
            dst: BufferLoadDst::B128([132, 133, 134, 135].map(Vgpr)),
            address: BufferAddress {
                vgpr_offset: Vgpr(160),
                rsrc: [0, 1, 2, 3].map(Sgpr),
                imm_offset: BufferImmOffset::new(offset).unwrap(),
            },
        };

        let line = "buffer_load_b128 v[132:135], v160, s[0:3], null offen";
        assert_eq!(lowered(line), load(0));
        assert_eq!(lowered(&format!("{line} offset:32768")), load(32768));

        let error = |line: &str| instruction_error(&with(line)).2;
        let destination = "expected a four-VGPR destination";
        let three = "buffer_load_b128 v[132:134], v160, s[0:3], null offen";
        assert_eq!(error(three), destination);
        let resource = "expected an aligned four-SGPR buffer resource";
        let unaligned = "buffer_load_b128 v[132:135], v160, s[1:4], null offen";
        assert_eq!(error(unaligned), resource);
        let offset = "expected an unsigned 23-bit byte offset";
        assert_eq!(error(&format!("{line} offset:0x800000")), offset);
        let scalar = "expected the null scalar offset";
        assert_eq!(
            error("buffer_load_b128 v[132:135], v160, s[0:3], s8 offen"),
            scalar
        );
        let form = "expected a VGPR with offen and an optional byte offset";
        assert_eq!(
            error("buffer_load_b128 v[132:135], v160, s[0:3], null"),
            form
        );
    }

    #[test]
    fn lowers_a_128_bit_buffer_store() {
        let with = |line: &str| COPY.replace("global_store_b32 v0, v1, s[2:3]", line);
        let lowered = |line: &str| lower(&with(line)).unwrap().instructions.as_slice()[5].clone();
        let store = |offset| BufferStore {
            src: BufferStoreSrc::B128([8, 9, 10, 11].map(Vgpr)),
            address: BufferAddress {
                vgpr_offset: Vgpr(4),
                rsrc: [0, 1, 2, 3].map(Sgpr),
                imm_offset: BufferImmOffset::new(offset).unwrap(),
            },
        };

        let line = "buffer_store_b128 v[8:11], v4, s[0:3], null offen";
        assert_eq!(lowered(line), store(0));
        assert_eq!(lowered(&format!("{line} offset:16")), store(16));

        let error = |line: &str| instruction_error(&with(line)).2;
        let source = "expected a four-VGPR source";
        let three = "buffer_store_b128 v[8:10], v4, s[0:3], null offen";
        assert_eq!(error(three), source);
        let count = "unsupported operand count";
        assert_eq!(error("buffer_store_b128 v[8:11], v4, s[0:3]"), count);
    }

    #[test]
    fn lowers_a_dual_instruction_into_two_halves() {
        let dual = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let halves = |line: &str| match lower(&dual(line)).unwrap().instructions.as_slice()[1] {
            Dual { halves } => halves,
            ref other => panic!("expected a dual instruction, not {other:?}"),
        };
        let zero = |dst| DualHalf::Unary {
            op: ir::UnaryOp::Mov32,
            dst: Vgpr(dst),
            src: Vop3Src::Vgpr(Vgpr(8)),
        };
        let second = |op, dst, constant, src1| DualHalf::Bin {
            op,
            dst: Vgpr(dst),
            src0: Vop3Src::Inline(constant),
            src1: Vop3Src::Vgpr(Vgpr(src1)),
        };

        // Each half is the single instruction it stands for.
        let and = "v_dual_mov_b32 v19, v8 :: v_dual_and_b32 v0, 0x810, v0";
        assert_eq!(
            halves(and),
            [zero(19), second(ir::BinOp::And32, 0, 0x810, 0)]
        );
        let shift = "v_dual_mov_b32 v24, v8 :: v_dual_lshlrev_b32 v173, 1, v12";
        let shifted = second(ir::BinOp::LShlRev32, 173, 1, 12);
        assert_eq!(halves(shift), [zero(24), shifted]);
        let add = "v_dual_mov_b32 v26, v8 :: v_dual_add_nc_u32 v175, 0, v1";
        assert_eq!(
            halves(add),
            [zero(26), second(ir::BinOp::AddU32, 175, 0, 1)]
        );
        let moves = "v_dual_mov_b32 v31, v8 :: v_dual_mov_b32 v32, v8";
        assert_eq!(halves(moves), [zero(31), zero(32)]);

        // The encoding takes one even and one odd destination.
        assert_eq!(
            instruction_error(&dual("v_dual_mov_b32 v2, 0 :: v_dual_mov_b32 v4, 0")),
            (
                1,
                "v_dual_mov_b32".into(),
                "one dst register must be even and the other odd"
            )
        );
        assert_eq!(
            instruction_error(&dual("v_dual_mov_b32 v1, 0 :: v_lshlrev_b32_e32 v0, 2, v0")),
            (1, "v_dual_mov_b32".into(), "unsupported instruction")
        );
    }

    #[test]
    fn lowers_a_matrix_multiply() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let multiply = |operands: &str| with(&format!("v_wmma_f32_16x16x16_f16 {operands}"));
        let kernel = lower(&multiply("v[8:15], v[134:137], v[128:131], v[8:15]")).unwrap();
        let expected = Wmma16x16x16F16 {
            dst: [8, 9, 10, 11, 12, 13, 14, 15].map(Vgpr),
            src_a: [134, 135, 136, 137].map(Vgpr),
            src_b: [128, 129, 130, 131].map(Vgpr),
            src_c: [8, 9, 10, 11, 12, 13, 14, 15].map(Vgpr),
        };
        assert_eq!(kernel.instructions.as_slice()[1], expected);

        // The result may lie apart from the accumulator, but not overlap it in part or a source.
        let error = |operands: &str| instruction_error(&multiply(operands)).2;
        assert!(lower(&multiply("v[16:23], v[134:137], v[128:131], v[8:15]")).is_ok());
        let accumulator = "expected the accumulator to be the destination or not overlap it";
        assert_eq!(
            error("v[12:19], v[134:137], v[128:131], v[8:15]"),
            accumulator
        );
        let sources = "expected A and B sources that do not overlap the destination";
        assert_eq!(error("v[8:15], v[12:15], v[128:131], v[8:15]"), sources);
        assert_eq!(error("v[8:15], v[134:137], v[5:8], v[8:15]"), sources);

        // The assembler also takes a constant accumulator.
        let constant = "expected an eight-VGPR accumulator";
        assert_eq!(error("v[8:15], v[134:137], v[128:131], 0"), constant);
    }

    #[test]
    fn lowers_a_128_bit_lds_store() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let lowered = |line: &str| lower(&with(line)).unwrap().instructions.as_slice()[1].clone();
        let store = |offset| DsStore {
            addr: Vgpr(175),
            offset,
            data: DsStoreData::B128([132, 133, 134, 135].map(Vgpr)),
        };

        assert_eq!(lowered("ds_store_b128 v175, v[132:135]"), store(0));
        let line = "ds_store_b128 v175, v[132:135] offset:512";
        assert_eq!(lowered(line), store(512));

        let error = |line: &str| instruction_error(&with(line)).2;
        let data = "expected a four-VGPR data source";
        assert_eq!(error("ds_store_b128 v175, v[132:134]"), data);
        let offset = "expected an unsigned 16-bit byte offset";
        let wide = "ds_store_b128 v175, v[132:135] offset:65536";
        assert_eq!(error(wide), offset);
    }

    #[test]
    fn lowers_a_128_bit_lds_load() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let lowered = |line: &str| lower(&with(line)).unwrap().instructions.as_slice()[1].clone();
        let load = |offset| DsLoad {
            dst: DsLoadDst::B128([134, 135, 136, 137].map(Vgpr)),
            addr: Vgpr(176),
            offset,
        };

        assert_eq!(lowered("ds_load_b128 v[134:137], v176"), load(0));
        let line = "ds_load_b128 v[134:137], v176 offset:16384";
        assert_eq!(lowered(line), load(16384));

        let error = |line: &str| instruction_error(&with(line)).2;
        let destination = "expected a four-VGPR destination";
        assert_eq!(error("ds_load_b128 v134, v176"), destination);
    }

    #[test]
    fn lowers_the_two_instructions_of_the_workgroup_barrier() {
        let with = |lines: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", lines);
        let error = |lines: &str| instruction_error(&with(lines));

        // The wave runs on between its signal and its wait.
        let apart = "s_barrier_signal -1\n\ts_clause 0x0\n\ts_barrier_wait -1";
        let kernel = lower(&with(apart)).unwrap();
        let expected = [BarrierSignal, Nop, BarrierWait];
        assert_eq!(kernel.instructions.as_slice()[1..4], expected);

        // A named barrier, and gfx950's one-instruction barrier.
        let named = "s_barrier_signal 1\n\ts_barrier_wait 1";
        let workgroup = "expected the workgroup barrier, -1";
        assert_eq!(error(named), (1, "s_barrier_signal".into(), workgroup));
        assert_eq!(
            error("s_barrier"),
            (1, "s_barrier".into(), "unsupported instruction")
        );
    }

    #[test]
    fn lowers_the_message_that_deallocates_the_vgprs() {
        let with = |line: &str| COPY.replace("s_endpgm", &format!("{line}\n\ts_endpgm"));

        let kernel = lower(&with("s_sendmsg sendmsg(MSG_DEALLOC_VGPRS)")).unwrap();
        assert_eq!(kernel.instructions.as_slice()[6..], [DeallocVgprs, EndPgm]);

        let message = "expected sendmsg(MSG_DEALLOC_VGPRS)";
        let interrupt = instruction_error(&with("s_sendmsg 1"));
        assert_eq!(interrupt, (6, "s_sendmsg".into(), message));
    }

    #[test]
    fn lowers_an_unsigned_comparison_and_a_select_on_scc() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);

        let kernel = lower(&with("s_cmp_ge_u32 s9, s2")).unwrap();
        let compare = ScalarCmp {
            op: ir::ScalarCmpOp::GeU32,
            src0: ScalarSrc::Sgpr(Sgpr(9)),
            src1: ScalarSrc::Sgpr(Sgpr(2)),
        };
        assert_eq!(kernel.instructions.as_slice()[1], compare);

        // A comparison has no destination.
        let with_dst = instruction_error(&with("s_cmp_ge_u32 s2, s3, 0"));
        let count = "unsupported operand count";
        assert_eq!(with_dst, (1, "s_cmp_ge_u32".into(), count));

        // Two different literals do not fit the encoding; inline constants do.
        let literals = instruction_error(&with("s_cselect_b32 s2, 100, 200"));
        let reason = "expected at most one 32-bit literal";
        assert_eq!(literals, (1, "s_cselect_b32".into(), reason));
        assert!(lower(&with("s_cselect_b32 s2, -1, 0")).is_ok());
        // 0x3e22f983 is the inline float 1/(2*pi).
        assert!(lower(&with("s_cselect_b32 s2, 0x3e22f983, 200")).is_ok());
    }

    #[test]
    fn lowers_the_scalar_shifts_and_bitwise_operations() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let op = |line: &str| match &lower(&with(line)).unwrap().instructions.as_slice()[1] {
            ScalarOp32 { op, .. } => *op,
            other => panic!("expected a scalar operation, not {other:?}"),
        };

        assert_eq!(op("s_and_b32 s12, s2, -8"), ir::ScalarOp32::AndB32);
        assert_eq!(op("s_lshl_b32 s3, s13, 5"), ir::ScalarOp32::LShlB32);
        assert_eq!(op("s_lshr_b32 s2, s2, 29"), ir::ScalarOp32::LShrB32);
        assert_eq!(op("s_ashr_i32 s2, ttmp9, 31"), ir::ScalarOp32::AShrI32);
        assert_eq!(op("s_xor_b32 s8, s15, s14"), ir::ScalarOp32::XorB32);
    }

    #[test]
    fn lowers_the_scalar_arithmetic() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let op = |line: &str| match &lower(&with(line)).unwrap().instructions.as_slice()[1] {
            ScalarOp32 { op, .. } => *op,
            other => panic!("expected a scalar operation, not {other:?}"),
        };

        assert_eq!(op("s_add_co_i32 s2, ttmp9, s2"), ir::ScalarOp32::AddI32);
        assert_eq!(op("s_sub_co_i32 s2, 1, s12"), ir::ScalarOp32::SubI32);
        assert_eq!(op("s_mul_i32 s8, s8, s3"), ir::ScalarOp32::MulI32);
        assert_eq!(op("s_mul_hi_u32 s8, s3, s8"), ir::ScalarOp32::MulHiU32);
    }

    #[test]
    fn lowers_a_signed_minimum_and_an_absolute_value() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let lowered = |line: &str| lower(&with(line)).unwrap().instructions.as_slice()[1].clone();

        let minimum = ScalarOp32 {
            op: ir::ScalarOp32::MinI32,
            dst: Sgpr(14),
            src0: ScalarSrc::Sgpr(Sgpr(2)),
            src1: ScalarSrc::Const(8),
        };
        assert_eq!(lowered("s_min_i32 s14, s2, 8"), minimum);

        let absolute = ScalarUnary32 {
            op: ir::ScalarUnaryOp32::AbsI32,
            dst: Sgpr(9),
            src: ScalarSrc::Sgpr(Sgpr(15)),
        };
        assert_eq!(lowered("s_abs_i32 s9, s15"), absolute);
        let two_sources = instruction_error(&with("s_abs_i32 s9, s15, s14"));
        let count = "unsupported operand count";
        assert_eq!(two_sources, (1, "s_abs_i32".into(), count));
    }

    #[test]
    fn lowers_an_unsigned_minimum_and_a_comparison_for_inequality() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let lowered = |line: &str| lower(&with(line)).unwrap().instructions.as_slice()[1].clone();

        let minimum = ScalarOp32 {
            op: ir::ScalarOp32::MinU32,
            dst: Sgpr(0),
            src0: ScalarSrc::Sgpr(Sgpr(9)),
            src1: ScalarSrc::Const(5),
        };
        assert_eq!(lowered("s_min_u32 s0, s9, 5"), minimum);

        let compare = ScalarCmp {
            op: ir::ScalarCmpOp::LgU32,
            src0: ScalarSrc::Sgpr(Sgpr(9)),
            src1: ScalarSrc::Const(8),
        };
        assert_eq!(lowered("s_cmp_lg_u32 s9, 8"), compare);
    }

    #[test]
    fn lowers_a_vector_operation_of_three_sources() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let lowered = |line: &str| lower(&with(line)).unwrap().instructions.as_slice()[1].clone();

        // Each source is a register, an inline constant or a literal.
        let and_or = TernaryOp {
            op: ir::TernaryOp::AndOr32,
            dst: Vgpr(1),
            srcs: [
                Vop3Src::Inline(0xe0),
                Vop3Src::Sgpr(Sgpr(3)),
                Vop3Src::Vgpr(Vgpr(1)),
            ],
        };
        assert_eq!(lowered("v_and_or_b32 v1, 0xe0, s3, v1"), and_or);

        let op = |line: &str| match lowered(line) {
            TernaryOp { op, .. } => op,
            other => panic!("expected an operation of three sources, not {other:?}"),
        };
        assert_eq!(op("v_lshl_or_b32 v160, v1, 7, v3"), ir::TernaryOp::LShlOr32);
        assert_eq!(op("v_bfe_i32 v0, v0, 4, 1"), ir::TernaryOp::BfeI32);

        let two_sources = instruction_error(&with("v_bfe_i32 v0, v0, 4"));
        let count = "unsupported operand count";
        assert_eq!(two_sources, (1, "v_bfe_i32".into(), count));
    }

    #[test]
    fn lowers_the_scalar_float_operations() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let lowered = |line: &str| lower(&with(line)).unwrap().instructions.as_slice()[1].clone();
        let unary = |op, src| ScalarUnaryF32 {
            op,
            dst: Sgpr(3),
            src: ScalarSrc::Sgpr(Sgpr(src)),
        };

        let to_float = unary(ir::ScalarUnaryOpF32::CvtF32U32, 2);
        assert_eq!(lowered("s_cvt_f32_u32 s3, s2"), to_float);
        let reciprocal = unary(ir::ScalarUnaryOpF32::RcpF32, 3);
        assert_eq!(lowered("v_s_rcp_f32 s3, s3"), reciprocal);
        let to_word = unary(ir::ScalarUnaryOpF32::CvtU32F32, 3);
        assert_eq!(lowered("s_cvt_u32_f32 s3, s3"), to_word);

        let product = ScalarMulF32 {
            dst: Sgpr(3),
            src0: ScalarSrc::Sgpr(Sgpr(3)),
            src1: ScalarSrc::Const(0x4f7f_fffe),
        };
        assert_eq!(lowered("s_mul_f32 s3, s3, 0x4f7ffffe"), product);
        let one_source = instruction_error(&with("s_mul_f32 s3, s3"));
        let count = "unsupported operand count";
        assert_eq!(one_source, (1, "s_mul_f32".into(), count));
    }

    #[test]
    fn lowers_a_64_bit_add() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let lowered = |line: &str| lower(&with(line)).unwrap().instructions.as_slice()[1].clone();
        let pair = |first| [Sgpr(first), Sgpr(first + 1)];

        let registers = AddScalar64 {
            dst: pair(6),
            src0: ScalarSrc64::Sgprs(pair(6)),
            src1: ScalarSrc64::Sgprs(pair(0)),
        };
        assert_eq!(lowered("s_add_nc_u64 s[6:7], s[6:7], s[0:1]"), registers);
        let literal = AddScalar64 {
            dst: pair(16),
            src0: ScalarSrc64::Sgprs(pair(6)),
            src1: ScalarSrc64::Const(0x80),
        };
        assert_eq!(lowered("s_add_nc_u64 s[16:17], s[6:7], 0x80"), literal);

        // Only a constant that extends alike by zeros or by its sign is accepted.
        let wide = instruction_error(&with("s_add_nc_u64 s[6:7], s[6:7], 0x80000000"));
        let source = "expected an SGPR pair or a constant with a defined 64-bit extension";
        assert_eq!(wide, (1, "s_add_nc_u64".into(), source));
        let literals = instruction_error(&with("s_add_nc_u64 s[6:7], 0x80, 0x100"));
        let reason = "expected at most one 32-bit literal";
        assert_eq!(literals, (1, "s_add_nc_u64".into(), reason));
    }

    #[test]
    fn lowers_a_64_bit_left_shift() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let lowered = |line: &str| lower(&with(line)).unwrap().instructions.as_slice()[1].clone();

        // The count is one word, not a pair.
        let by_constant = ShiftScalar64 {
            op: ir::ScalarShift64::LShlB64,
            dst: [Sgpr(0), Sgpr(1)],
            src: ScalarSrc64::Sgprs([Sgpr(8), Sgpr(9)]),
            shift: ScalarSrc::Const(17),
        };
        assert_eq!(lowered("s_lshl_b64 s[0:1], s[8:9], 17"), by_constant);
        let pair = instruction_error(&with("s_lshl_b64 s[0:1], s[8:9], s[6:7]"));
        let count = "expected an SGPR or a 32-bit constant count or index";
        assert_eq!(pair, (1, "s_lshl_b64".into(), count));

        // A shifted literal and a literal count fit one encoding only when they are equal.
        let literals = instruction_error(&with("s_lshl_b64 s[2:3], 100, 200"));
        let reason = "expected at most one 32-bit literal";
        assert_eq!(literals, (1, "s_lshl_b64".into(), reason));
        assert!(lower(&with("s_lshl_b64 s[2:3], 100, 100")).is_ok());
    }

    #[test]
    fn lowers_a_branch_on_scc_to_the_instruction_its_label_precedes() {
        let with = |lines: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", lines);

        let back = lower(&with(
            ".Lback:\n\ts_cmp_lg_u32 s9, 8\n\ts_cbranch_scc1 .Lback",
        ))
        .unwrap();
        let taken_if_set = CondBranch {
            condition: BranchCondition::Scc1,
            target: InstrId(1),
        };
        assert_eq!(back.instructions.as_slice()[2], taken_if_set);

        let undefined = instruction_error(&with("s_cbranch_scc1 .Lnowhere"));
        assert_eq!(undefined, (1, "s_cbranch_scc1".into(), "undefined label"));
        let register = instruction_error(&with("s_cbranch_scc1 s2"));
        assert_eq!(register, (1, "s_cbranch_scc1".into(), "expected a label"));
    }

    #[test]
    fn lowers_a_scalar_move() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let moved = |line: &str| lower(&with(line)).unwrap().instructions.as_slice()[1].clone();
        let to = |dst, src| MovScalar32 {
            dst: Sgpr(dst),
            src,
        };

        assert_eq!(moved("s_mov_b32 s0, s6"), to(0, ScalarSrc::Sgpr(Sgpr(6))));
        let literal = to(3, ScalarSrc::Const(0x3102_7000));
        assert_eq!(moved("s_mov_b32 s3, 0x31027000"), literal);

        let to_vgpr = instruction_error(&with("s_mov_b32 v6, s2"));
        let destination = "expected one destination SGPR";
        assert_eq!(to_vgpr, (1, "s_mov_b32".into(), destination));
    }

    #[test]
    fn reads_ttmp9_and_writes_no_ttmp_register() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);

        let kernel = lower(&with("v_lshlrev_b32_e32 v1, ttmp9, v0")).unwrap();
        let shift = BinOp {
            op: ir::BinOp::LShlRev32,
            dst: Vgpr(1),
            src0: Vop3Src::Sgpr(Sgpr::TTMP9),
            src1: Vop3Src::Vgpr(Vgpr(0)),
        };
        assert_eq!(kernel.instructions.as_slice()[1], shift);

        // ttmp7 holds the workgroup's Y and Z, which are not modeled.
        let source = "expected a VGPR, an SGPR or a constant first source";
        let other = instruction_error(&with("v_lshlrev_b32_e32 v1, ttmp7, v0"));
        assert_eq!(other, (1, "v_lshlrev_b32_e32".into(), source));

        let written = instruction_error(&with("v_lshlrev_b32_e32 ttmp9, 2, v0"));
        let destination = "expected one destination VGPR";
        assert_eq!(written, (1, "v_lshlrev_b32_e32".into(), destination));
    }

    #[test]
    fn lowers_a_field_extract_of_ttmp8() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);

        let kernel = lower(&with("s_bfe_u32 s13, ttmp8, 0x50019")).unwrap();
        let extract = ScalarOp32 {
            op: ir::ScalarOp32::BfeU32,
            dst: Sgpr(13),
            src0: ScalarSrc::Sgpr(Sgpr::TTMP8),
            src1: ScalarSrc::Const(0x50019),
        };
        assert_eq!(kernel.instructions.as_slice()[1], extract);
    }
}
