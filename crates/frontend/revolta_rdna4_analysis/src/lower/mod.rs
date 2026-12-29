//! Lowering parsed RDNA 4 assembly into typed instructions for symbolic execution.

use std::collections::BTreeMap;
use std::fmt;

use id_collections::IdVec;

use crate::frontend::ast::{Instruction, Kernel, Operand, RegFile};
use crate::ir::{
    self, BranchCondition, BufferAddress, BufferImmOffset, BufferLoadDst, BufferStoreSrc,
    DsLoadDst, DsStoreData, DualHalf, GlobalAddress, GlobalLoadDst, GlobalStoreSrc, InstrId,
    LaneMask, LoweredInstr, LoweredKernel, ScalarCmpOp, ScalarDst, ScalarLoadDst, ScalarSrc,
    ScalarSrc64, Sgpr, Vgpr, Vop3Src,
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
        .collect::<Result<Vec<_>, _>>()?;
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
        ("s_load_b32", [dst, base, offset]) => lower_scalar_load(
            sgpr(dst)
                .map(ScalarLoadDst::B32)
                .ok_or("expected one destination SGPR")?,
            base,
            offset,
        ),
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
        ("s_load_b256", [dst, base, offset]) => lower_scalar_load(
            sgprs(dst)
                .map(ScalarLoadDst::B256)
                .ok_or("expected an aligned eight-SGPR destination")?,
            base,
            offset,
        ),
        ("s_load_b512", [dst, base, offset]) => lower_scalar_load(
            sgprs(dst)
                .map(ScalarLoadDst::B512)
                .ok_or("expected an aligned sixteen-SGPR destination")?,
            base,
            offset,
        ),
        ("s_movk_i32", [dst, src]) => Ok(MovScalar32 {
            dst: ScalarDst::Sgpr(sgpr(dst).ok_or("expected one destination SGPR")?),
            src: ScalarSrc::Const(simm16(src).ok_or("expected a 16-bit integer")?),
        }),
        ("s_mov_b32", [dst, src]) => Ok(MovScalar32 {
            dst: scalar_dst(dst)?,
            src: scalar_source(src).ok_or("expected an SGPR or a 32-bit constant source")?,
        }),
        ("s_mov_b64", [dst, src]) => Ok(MovScalar64 {
            dst: sgprs(dst).ok_or("expected an aligned SGPR destination pair")?,
            src: scalar_source64(src)?,
        }),
        // NOT shares XOR's concrete-word evaluation and nonzero-result SCC rule.
        ("s_not_b32", [dst, src]) => Ok(ScalarOp32 {
            op: ir::ScalarOp32::XorB32,
            dst: sgpr(dst).ok_or("expected one destination SGPR")?,
            src0: scalar_source(src).ok_or("expected an SGPR or a 32-bit constant source")?,
            src1: ScalarSrc::Const(u32::MAX),
        }),
        ("s_not_b64", [dst, src]) => Ok(ScalarOp64 {
            op: ir::ScalarOp64::XorB64,
            dst: sgprs(dst).ok_or("expected an aligned SGPR destination pair")?,
            src0: scalar_source64(src)?,
            src1: ScalarSrc64::Const(u64::MAX),
        }),
        ("s_add_co_i32", operands) => lower_scalar_op32(ir::ScalarOp32::AddI32, operands),
        ("s_lshl1_add_u32", operands) => lower_scalar_op32(ir::ScalarOp32::LShlAddU32(1), operands),
        ("s_lshl2_add_u32", operands) => lower_scalar_op32(ir::ScalarOp32::LShlAddU32(2), operands),
        ("s_lshl3_add_u32", operands) => lower_scalar_op32(ir::ScalarOp32::LShlAddU32(3), operands),
        ("s_lshl4_add_u32", operands) => lower_scalar_op32(ir::ScalarOp32::LShlAddU32(4), operands),
        ("s_addk_co_i32", [dst, src]) => {
            let dst = sgpr(dst).ok_or("expected one destination SGPR")?;
            Ok(ScalarOp32 {
                op: ir::ScalarOp32::AddI32,
                dst,
                src0: ScalarSrc::Sgpr(dst),
                src1: ScalarSrc::Const(simm16(src).ok_or("expected a 16-bit integer")?),
            })
        }
        ("s_sub_co_i32", operands) => lower_scalar_op32(ir::ScalarOp32::SubI32, operands),
        ("s_sub_co_u32", operands) => lower_scalar_op32(ir::ScalarOp32::SubU32, operands),
        ("s_sub_co_ci_u32", operands) => lower_scalar_op32(ir::ScalarOp32::SubbU32, operands),
        ("s_mul_i32", operands) => lower_scalar_op32(ir::ScalarOp32::MulI32, operands),
        ("s_mul_hi_i32", operands) => lower_scalar_op32(ir::ScalarOp32::MulHiI32, operands),
        ("s_min_i32", operands) => lower_scalar_op32(ir::ScalarOp32::MinI32, operands),
        ("s_min_u32", operands) => lower_scalar_op32(ir::ScalarOp32::MinU32, operands),
        ("s_max_i32", operands) => lower_scalar_op32(ir::ScalarOp32::MaxI32, operands),
        ("s_max_u32", operands) => lower_scalar_op32(ir::ScalarOp32::MaxU32, operands),
        ("s_and_b32", operands) => lower_scalar_op32(ir::ScalarOp32::AndB32, operands),
        ("s_or_b32", operands) => lower_scalar_op32(ir::ScalarOp32::OrB32, operands),
        ("s_xor_b32", operands) => lower_scalar_op32(ir::ScalarOp32::XorB32, operands),
        ("s_and_not1_b32", operands) => lower_scalar_op32(ir::ScalarOp32::AndN2B32, operands),
        ("s_or_not1_b32", operands) => lower_scalar_op32(ir::ScalarOp32::OrN2B32, operands),
        ("s_nand_b32", operands) => lower_scalar_op32(ir::ScalarOp32::NandB32, operands),
        ("s_nor_b32", operands) => lower_scalar_op32(ir::ScalarOp32::NorB32, operands),
        ("s_xnor_b32", operands) => lower_scalar_op32(ir::ScalarOp32::XnorB32, operands),
        ("s_lshr_b32", operands) => lower_scalar_op32(ir::ScalarOp32::LShrB32, operands),
        ("s_cselect_b32", operands) => lower_scalar_op32(ir::ScalarOp32::CSelectB32, operands),
        ("s_and_b64", operands) => lower_scalar_op64(ir::ScalarOp64::AndB64, operands),
        ("s_or_b64", operands) => lower_scalar_op64(ir::ScalarOp64::OrB64, operands),
        ("s_xor_b64", operands) => lower_scalar_op64(ir::ScalarOp64::XorB64, operands),
        ("s_or_not1_b64", operands) => lower_scalar_op64(ir::ScalarOp64::OrN2B64, operands),
        ("s_nand_b64", operands) => lower_scalar_op64(ir::ScalarOp64::NandB64, operands),
        ("s_nor_b64", operands) => lower_scalar_op64(ir::ScalarOp64::NorB64, operands),
        ("s_xnor_b64", operands) => lower_scalar_op64(ir::ScalarOp64::XnorB64, operands),
        ("s_lshl_b64", operands) => lower_scalar_shift64(ir::ScalarShift64::LShlB64, operands),
        ("s_lshr_b64", operands) => lower_scalar_shift64(ir::ScalarShift64::LShrB64, operands),
        ("s_ashr_i64", operands) => lower_scalar_shift64(ir::ScalarShift64::AShrI64, operands),
        ("s_cmp_lt_i32", operands) => lower_scalar_cmp(ir::ScalarCmpOp::LtI32, operands),
        ("s_cmp_eq_i32", operands) => lower_scalar_cmp(ir::ScalarCmpOp::EqI32, operands),
        ("s_cmp_le_i32", operands) => lower_scalar_cmp(ir::ScalarCmpOp::LeI32, operands),
        ("s_cmp_gt_i32", operands) => lower_scalar_cmp(ir::ScalarCmpOp::GtI32, operands),
        ("s_cmp_lg_i32", operands) => lower_scalar_cmp(ir::ScalarCmpOp::LgI32, operands),
        ("s_cmp_ge_i32", operands) => lower_scalar_cmp(ir::ScalarCmpOp::GeI32, operands),
        ("s_cmp_lt_u32", operands) => lower_scalar_cmp(ir::ScalarCmpOp::LtU32, operands),
        ("s_cmp_eq_u32", operands) => lower_scalar_cmp(ir::ScalarCmpOp::EqU32, operands),
        ("s_cmp_le_u32", operands) => lower_scalar_cmp(ir::ScalarCmpOp::LeU32, operands),
        ("s_cmp_gt_u32", operands) => lower_scalar_cmp(ir::ScalarCmpOp::GtU32, operands),
        ("s_cmp_lg_u32", operands) => lower_scalar_cmp(ir::ScalarCmpOp::LgU32, operands),
        ("s_cmp_ge_u32", operands) => lower_scalar_cmp(ir::ScalarCmpOp::GeU32, operands),
        ("s_cmp_eq_u64", operands) => lower_scalar_cmp64(ir::ScalarCmp64Op::EqU64, operands),
        ("s_cmp_lg_u64", operands) => lower_scalar_cmp64(ir::ScalarCmp64Op::LgU64, operands),
        ("s_bitcmp0_b32", operands) => lower_scalar_cmp(ir::ScalarCmpOp::BitCmp0B32, operands),
        ("s_bitcmp1_b32", operands) => lower_scalar_cmp(ir::ScalarCmpOp::BitCmp1B32, operands),
        ("s_bitcmp0_b64", operands) => lower_bitcmp64(false, operands),
        ("s_bitcmp1_b64", operands) => lower_bitcmp64(true, operands),
        ("s_cbranch_scc0", [target]) => Ok(CondBranch {
            condition: BranchCondition::Scc0,
            target: branch_target(target, labels)?,
        }),
        ("s_cbranch_scc1", [target]) => Ok(CondBranch {
            condition: BranchCondition::Scc1,
            target: branch_target(target, labels)?,
        }),
        ("s_cbranch_vccnz", [target]) => Ok(CondBranch {
            condition: BranchCondition::VccNz,
            target: branch_target(target, labels)?,
        }),
        ("s_cbranch_vccz", [target]) => Ok(CondBranch {
            condition: BranchCondition::VccZ,
            target: branch_target(target, labels)?,
        }),
        ("s_cbranch_execz", [target]) => Ok(CondBranch {
            condition: BranchCondition::ExecZ,
            target: branch_target(target, labels)?,
        }),
        ("s_cbranch_execnz", [target]) => Ok(CondBranch {
            condition: BranchCondition::ExecNz,
            target: branch_target(target, labels)?,
        }),
        ("v_readfirstlane_b32", [dst, src]) => Ok(ReadFirstLane {
            dst: sgpr(dst).ok_or("expected one destination SGPR")?,
            src: vgpr(src).ok_or("expected one source VGPR")?,
        }),
        ("v_and_b32_e32", operands) => lower_bin_op(ir::BinOp::And32, operands),
        ("v_or_b32_e32", operands) => lower_bin_op(ir::BinOp::Or32, operands),
        ("v_xor_b32_e32", operands) => lower_bin_op(ir::BinOp::Xor32, operands),
        ("v_lshlrev_b32_e32", operands) => lower_bin_op(ir::BinOp::LShlRev32, operands),
        ("v_lshrrev_b32_e32", operands) => lower_bin_op(ir::BinOp::LShrRev32, operands),
        ("v_add_nc_u32_e32", operands) => lower_bin_op(ir::BinOp::AddU32, operands),
        ("v_sub_nc_u32_e32", operands) => lower_bin_op(ir::BinOp::SubU32, operands),
        ("v_subrev_nc_u32_e32", operands) => lower_bin_op(ir::BinOp::SubRevU32, operands),
        ("v_ashrrev_i32_e32", operands) => lower_bin_op(ir::BinOp::AShrRevI32, operands),
        ("v_min_i32_e32", operands) => lower_bin_op(ir::BinOp::MinI32, operands),
        ("v_max_i32_e32", operands) => lower_bin_op(ir::BinOp::MaxI32, operands),
        ("v_min_u32_e32", operands) => lower_bin_op(ir::BinOp::MinU32, operands),
        ("v_max_u32_e32", operands) => lower_bin_op(ir::BinOp::MaxU32, operands),
        ("v_mul_u32_u24_e32", operands) => lower_bin_op(ir::BinOp::MulU32U24, operands),
        ("v_mul_hi_u32_u24_e32", operands) => lower_bin_op(ir::BinOp::MulHiU32U24, operands),
        ("v_mul_i32_i24_e32", operands) => lower_bin_op(ir::BinOp::MulI32I24, operands),
        ("v_mul_hi_i32_i24_e32", operands) => lower_bin_op(ir::BinOp::MulHiI32I24, operands),
        ("v_add_f32_e32", operands) => lower_bin_op(ir::BinOp::AddF32, operands),
        ("v_sub_f32_e32", operands) => lower_bin_op(ir::BinOp::SubF32, operands),
        ("v_subrev_f32_e32", operands) => lower_bin_op(ir::BinOp::SubRevF32, operands),
        ("v_mul_f32_e32", operands) => lower_bin_op(ir::BinOp::MulF32, operands),
        ("v_min_num_f32_e32", operands) => lower_bin_op(ir::BinOp::MinF32, operands),
        ("v_max_num_f32_e32", operands) => lower_bin_op(ir::BinOp::MaxF32, operands),
        ("v_ldexp_f32", [dst, src0, src1]) => Ok(LdexpF32 {
            dst: vgpr(dst).ok_or("expected one destination VGPR")?,
            src0: bin_op_source(src0)
                .ok_or("expected a VGPR, an SGPR or a constant first source")?,
            src1: bin_op_source(src1)
                .ok_or("expected a VGPR, an SGPR or a constant second source")?,
        }),
        ("v_cmp_lt_f32_e32", operands) => lower_cmp(ir::CmpOp::LtF32, operands),
        ("v_cmp_le_f32_e32", operands) => lower_cmp(ir::CmpOp::LeF32, operands),
        ("v_cmp_eq_f32_e32", operands) => lower_cmp(ir::CmpOp::EqF32, operands),
        ("v_cmp_lg_f32_e32", operands) => lower_cmp(ir::CmpOp::LgF32, operands),
        ("v_cmp_gt_f32_e32", operands) => lower_cmp(ir::CmpOp::GtF32, operands),
        ("v_cmp_ge_f32_e32", operands) => lower_cmp(ir::CmpOp::GeF32, operands),
        // Over Revolta's NaN-free reals, each negated comparison equals the opposite ordered one.
        ("v_cmp_nge_f32_e32", operands) => lower_cmp(ir::CmpOp::LtF32, operands),
        ("v_cmp_nlg_f32_e32", operands) => lower_cmp(ir::CmpOp::EqF32, operands),
        ("v_cmp_ngt_f32_e32", operands) => lower_cmp(ir::CmpOp::LeF32, operands),
        ("v_cmp_nle_f32_e32", operands) => lower_cmp(ir::CmpOp::GtF32, operands),
        ("v_cmp_neq_f32_e32", operands) => lower_cmp(ir::CmpOp::LgF32, operands),
        ("v_cmp_nlt_f32_e32", operands) => lower_cmp(ir::CmpOp::GeF32, operands),
        (mnemonic, operands) if cmp64_opcode(mnemonic).is_some() => lower_cmp64(mnemonic, operands),
        ("v_cmp_lt_f32_e64", operands) => lower_cmp_e64(ir::CmpOp::LtF32, operands),
        ("v_cmp_eq_f32_e64", operands) => lower_cmp_e64(ir::CmpOp::EqF32, operands),
        ("v_cmp_le_f32_e64", operands) => lower_cmp_e64(ir::CmpOp::LeF32, operands),
        ("v_cmp_gt_f32_e64", operands) => lower_cmp_e64(ir::CmpOp::GtF32, operands),
        ("v_cmp_lg_f32_e64", operands) => lower_cmp_e64(ir::CmpOp::LgF32, operands),
        ("v_cmp_ge_f32_e64", operands) => lower_cmp_e64(ir::CmpOp::GeF32, operands),
        // Over Revolta's NaN-free reals, each negated comparison equals the opposite ordered one.
        ("v_cmp_nge_f32_e64", operands) => lower_cmp_e64(ir::CmpOp::LtF32, operands),
        ("v_cmp_nlg_f32_e64", operands) => lower_cmp_e64(ir::CmpOp::EqF32, operands),
        ("v_cmp_ngt_f32_e64", operands) => lower_cmp_e64(ir::CmpOp::LeF32, operands),
        ("v_cmp_nle_f32_e64", operands) => lower_cmp_e64(ir::CmpOp::GtF32, operands),
        ("v_cmp_neq_f32_e64", operands) => lower_cmp_e64(ir::CmpOp::LgF32, operands),
        ("v_cmp_nlt_f32_e64", operands) => lower_cmp_e64(ir::CmpOp::GeF32, operands),
        ("v_cmp_eq_u32_e64", operands) => lower_cmp_e64(ir::CmpOp::EqU32, operands),
        ("v_cmp_ne_u32_e64", operands) => lower_cmp_e64(ir::CmpOp::NeU32, operands),
        ("v_cndmask_b32_e64", [dst, src0, src1, mask]) => Ok(CndMask32E64 {
            dst: vgpr(dst).ok_or("expected one destination VGPR")?,
            src0: bin_op_source(src0)
                .ok_or("expected a VGPR, an SGPR or a constant first source")?,
            src1: bin_op_source(src1)
                .ok_or("expected a VGPR, an SGPR or a constant second source")?,
            mask: lane_mask(mask).ok_or("expected vcc_lo or an SGPR as the mask")?,
        }),
        ("v_cndmask_b32_e32", [dst, src0, src1, vcc]) => {
            expect_vcc(vcc)?;
            Ok(CndMask32 {
                dst: vgpr(dst).ok_or("expected one destination VGPR")?,
                src0: bin_op_source(src0)
                    .ok_or("expected a VGPR, an SGPR or a 32-bit constant first source")?,
                src1: vgpr(src1).ok_or("expected one VGPR second source")?,
            })
        }
        ("v_mov_b32_e32", operands) => lower_unary_op(ir::UnaryOp::Mov32, operands),
        // From GFX10 on the e64 encoding takes a 32-bit literal too.
        ("v_not_b32_e32" | "v_not_b32_e64", operands) => {
            lower_unary_op(ir::UnaryOp::Not32, operands)
        }
        ("v_cvt_f32_i32_e32", operands) => lower_unary_op(ir::UnaryOp::CvtF32I32, operands),
        ("v_cvt_f32_u32_e32", operands) => lower_unary_op(ir::UnaryOp::CvtF32U32, operands),
        ("v_cvt_i32_f32_e32", operands) => lower_unary_op(ir::UnaryOp::CvtI32F32, operands),
        ("v_cvt_u32_f32_e32", operands) => lower_unary_op(ir::UnaryOp::CvtU32F32, operands),
        ("v_exp_f32_e32", operands) => lower_unary_op(ir::UnaryOp::Exp2F32, operands),
        ("v_rcp_f32_e32", operands) => lower_unary_op(ir::UnaryOp::RcpF32, operands),
        ("v_add_lshl_u32", operands) => lower_ternary_op(ir::TernaryOp::AddLShl32, operands),
        ("v_bfe_u32", operands) => lower_ternary_op(ir::TernaryOp::Bfe32, operands),
        ("v_lshl_or_b32", operands) => lower_ternary_op(ir::TernaryOp::LShlOr32, operands),
        ("v_or3_b32", operands) => lower_ternary_op(ir::TernaryOp::Or3_32, operands),
        ("v_lshl_add_u32", operands) => lower_ternary_op(ir::TernaryOp::LShlAdd32, operands),
        ("v_add3_u32", operands) => lower_ternary_op(ir::TernaryOp::Add3_32, operands),
        ("v_and_or_b32", operands) => lower_ternary_op(ir::TernaryOp::AndOr32, operands),
        ("v_xad_u32", operands) => lower_ternary_op(ir::TernaryOp::Xad32, operands),
        ("v_bfi_b32", operands) => lower_ternary_op(ir::TernaryOp::Bfi32, operands),
        ("v_bfe_i32", operands) => lower_ternary_op(ir::TernaryOp::BfeI32, operands),
        ("v_alignbit_b32", operands) => lower_align(ir::TernaryOp::AlignBit32, operands),
        ("v_alignbyte_b32", operands) => lower_align(ir::TernaryOp::AlignByte32, operands),
        ("v_mad_u32_u24", operands) => lower_ternary_op(ir::TernaryOp::MadU32U24, operands),
        ("v_mad_i32_i24", operands) => lower_ternary_op(ir::TernaryOp::MadI32I24, operands),
        ("v_min3_i32", operands) => lower_ternary_op(ir::TernaryOp::Min3I32, operands),
        ("v_min3_u32", operands) => lower_ternary_op(ir::TernaryOp::Min3U32, operands),
        ("v_max3_i32", operands) => lower_ternary_op(ir::TernaryOp::Max3I32, operands),
        ("v_max3_u32", operands) => lower_ternary_op(ir::TernaryOp::Max3U32, operands),
        ("v_med3_i32", operands) => lower_ternary_op(ir::TernaryOp::Med3I32, operands),
        ("v_med3_u32", operands) => lower_ternary_op(ir::TernaryOp::Med3U32, operands),
        // `minimum3`/`maximum3` differ from `min3_num`/`max3_num` only on NaN, which Revolta's
        // reals do not have.
        ("v_min3_num_f32" | "v_minimum3_f32", operands) => {
            lower_ternary_op(ir::TernaryOp::Min3F32, operands)
        }
        ("v_max3_num_f32" | "v_maximum3_f32", operands) => {
            lower_ternary_op(ir::TernaryOp::Max3F32, operands)
        }
        ("v_med3_num_f32", operands) => lower_ternary_op(ir::TernaryOp::Med3F32, operands),
        (
            opcode @ ("v_add_co_u32"
            | "v_sub_co_u32"
            | "v_subrev_co_u32"
            | "v_add_co_ci_u32_e32"
            | "v_add_co_ci_u32_e64"
            | "v_sub_co_ci_u32_e32"
            | "v_sub_co_ci_u32_e64"
            | "v_subrev_co_ci_u32_e32"
            | "v_subrev_co_ci_u32_e64"),
            operands,
        ) => lower_carry_op(opcode, operands),
        ("v_fma_f32", [dst, src0, src1, src2]) => Ok(FmaF32 {
            dst: vgpr(dst).ok_or("expected one destination VGPR")?,
            src0: bin_op_source(src0)
                .ok_or("expected a VGPR, an SGPR or a constant first source")?,
            src1: bin_op_source(src1)
                .ok_or("expected a VGPR, an SGPR or a constant second source")?,
            src2: bin_op_source(src2)
                .ok_or("expected a VGPR, an SGPR or a constant third source")?,
        }),
        ("v_fmac_f32_e32", operands) => lower_fmac(operands),
        ("global_load_b32", [dst, vaddr, saddr, offset @ ..]) => Ok(GlobalLoad {
            dst: GlobalLoadDst::B32(vgpr(dst).ok_or("expected one destination VGPR")?),
            address: global_address(vaddr, saddr, offset)?,
        }),
        ("global_load_b96", [dst, vaddr, saddr, offset @ ..]) => Ok(GlobalLoad {
            dst: GlobalLoadDst::B96(vgprs(dst).ok_or("expected a three-VGPR destination")?),
            address: global_address(vaddr, saddr, offset)?,
        }),
        ("global_load_b128", [dst, vaddr, saddr, offset @ ..]) => Ok(GlobalLoad {
            dst: GlobalLoadDst::B128(vgprs(dst).ok_or("expected a four-VGPR destination")?),
            address: global_address(vaddr, saddr, offset)?,
        }),
        ("global_store_b32", [vaddr, src, saddr, offset @ ..]) => Ok(GlobalStore {
            src: GlobalStoreSrc::B32(vgpr(src).ok_or("expected one source VGPR")?),
            address: global_address(vaddr, saddr, offset)?,
        }),
        ("global_store_b64", [vaddr, src, saddr, offset @ ..]) => Ok(GlobalStore {
            src: GlobalStoreSrc::B64(vgprs(src).ok_or("expected a VGPR source pair")?),
            address: global_address(vaddr, saddr, offset)?,
        }),
        ("global_store_b96", [vaddr, src, saddr, offset @ ..]) => Ok(GlobalStore {
            src: GlobalStoreSrc::B96(vgprs(src).ok_or("expected a three-VGPR source")?),
            address: global_address(vaddr, saddr, offset)?,
        }),
        ("global_store_b128", [vaddr, src, saddr, offset @ ..]) => Ok(GlobalStore {
            src: GlobalStoreSrc::B128(vgprs(src).ok_or("expected a four-VGPR source")?),
            address: global_address(vaddr, saddr, offset)?,
        }),
        ("buffer_store_b16", [src, vaddr, rsrc, soffset, modifiers @ ..]) => Ok(BufferStore {
            src: BufferStoreSrc::B16(vgpr(src).ok_or("expected one source VGPR")?),
            address: buffer_address(vaddr, rsrc, soffset, modifiers)?,
        }),
        ("buffer_load_u16", [dst, vaddr, rsrc, soffset, modifiers @ ..]) => Ok(BufferLoad {
            dst: BufferLoadDst::U16(vgpr(dst).ok_or("expected one destination VGPR")?),
            address: buffer_address(vaddr, rsrc, soffset, modifiers)?,
        }),
        ("buffer_load_b32", [dst, vaddr, rsrc, soffset, modifiers @ ..]) => Ok(BufferLoad {
            dst: BufferLoadDst::B32(vgpr(dst).ok_or("expected one destination VGPR")?),
            address: buffer_address(vaddr, rsrc, soffset, modifiers)?,
        }),
        ("global_inv", []) => Ok(GlobalInv),
        ("ds_store_b32", [addr, data, offset @ ..]) => Ok(DsStore {
            addr: vgpr(addr).ok_or("expected one address VGPR")?,
            offset: lds_offset(offset)?,
            data: DsStoreData::B32(vgpr(data).ok_or("expected one data VGPR")?),
        }),
        ("ds_load_b32", [dst, addr, offset @ ..]) => Ok(DsLoad {
            dst: DsLoadDst::B32(vgpr(dst).ok_or("expected one destination VGPR")?),
            addr: vgpr(addr).ok_or("expected one address VGPR")?,
            offset: lds_offset(offset)?,
        }),
        ("ds_bpermute_b32", [dst, addr, src, offset @ ..]) => Ok(DsBPermute {
            dst: vgpr(dst).ok_or("expected one destination VGPR")?,
            addr: vgpr(addr).ok_or("expected one address VGPR")?,
            src: vgpr(src).ok_or("expected one source VGPR")?,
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
        ("s_wait_loadcnt_dscnt", [counts]) => lower_loadcnt_dscnt(counts),
        // RDNA 4's S_CLAUSE holds the clause's length less one in SIMM16[5:0].
        ("s_clause", [length]) => {
            immediate(length, 63).ok_or("expected a clause length from 0 to 63")?;
            Ok(Clause)
        }
        ("s_barrier_signal", [Operand::Imm(-1)]) => Ok(BarrierSignal),
        ("s_barrier_wait", [Operand::Imm(-1)]) => Ok(BarrierWait),
        ("s_barrier_signal" | "s_barrier_wait", [_]) => Err("expected the workgroup barrier, -1"),
        ("s_delay_alu", []) => Ok(DelayAlu),
        ("s_wait_alu", []) => Ok(WaitAlu),
        ("s_nop", [wait_states]) => {
            immediate(wait_states, 15).ok_or("expected a wait count from 0 to 15")?;
            Ok(Nop)
        }
        ("s_endpgm", []) => Ok(EndPgm),
        (
            "s_load_b32"
            | "s_load_b64"
            | "s_load_b128"
            | "s_load_b256"
            | "s_load_b512"
            | "s_movk_i32"
            | "s_mov_b32"
            | "s_mov_b64"
            | "s_not_b32"
            | "s_not_b64"
            | "s_addk_co_i32"
            | "s_cbranch_scc0"
            | "s_cbranch_scc1"
            | "s_cbranch_vccnz"
            | "s_cbranch_vccz"
            | "s_cbranch_execz"
            | "s_cbranch_execnz"
            | "global_load_b32"
            | "global_load_b96"
            | "global_load_b128"
            | "global_store_b32"
            | "global_store_b64"
            | "global_store_b96"
            | "global_store_b128"
            | "buffer_store_b16"
            | "buffer_load_u16"
            | "buffer_load_b32"
            | "v_readfirstlane_b32"
            | "v_fma_f32"
            | "v_ldexp_f32"
            | "v_cndmask_b32_e64"
            | "v_cndmask_b32_e32"
            | "ds_store_b32"
            | "ds_load_b32"
            | "ds_bpermute_b32"
            | "s_wait_loadcnt"
            | "s_wait_dscnt"
            | "s_wait_kmcnt"
            | "s_wait_loadcnt_dscnt"
            | "s_barrier_signal"
            | "s_barrier_wait"
            | "s_clause"
            | "s_nop"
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
        // RDNA 4's SMEM IOFFSET has 24 bits.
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

fn lower_scalar_op64(
    op: ir::ScalarOp64,
    operands: &[Operand],
) -> Result<LoweredInstr, &'static str> {
    let [dst, src0, src1] = operands else {
        return Err("unsupported operand count");
    };
    let (src0, src1) = scalar_sources64(src0, src1)?;
    Ok(LoweredInstr::ScalarOp64 {
        op,
        dst: sgprs(dst).ok_or("expected an aligned SGPR destination pair")?,
        src0,
        src1,
    })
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

fn lower_scalar_cmp64(
    op: ir::ScalarCmp64Op,
    operands: &[Operand],
) -> Result<LoweredInstr, &'static str> {
    let [src0, src1] = operands else {
        return Err("unsupported operand count");
    };
    let (src0, src1) = scalar_sources64(src0, src1)?;
    Ok(LoweredInstr::ScalarCmp64 { op, src0, src1 })
}

fn lower_bitcmp64(expected: bool, operands: &[Operand]) -> Result<LoweredInstr, &'static str> {
    let [src, index] = operands else {
        return Err("unsupported operand count");
    };
    let (src, index) = scalar_source64_and_word(src, index)?;
    Ok(LoweredInstr::BitCmpScalar64 {
        src,
        index,
        expected,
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
}

fn scalar_source(operand: &Operand) -> Option<ScalarSrc> {
    constant(operand)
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

/// `dst, carry_out, src0, src1[, carry_in]`; the e32 encoding's carries are VCC, and the other
/// encoding may discard its carry out in `null`.
fn lower_carry_op(opcode: &str, operands: &[Operand]) -> Result<LoweredInstr, &'static str> {
    let name = opcode.trim_end_matches("_e32").trim_end_matches("_e64");
    let op = match name {
        "v_add_co_u32" => ir::CarryOp::Add,
        "v_add_co_ci_u32" => ir::CarryOp::Addc,
        "v_sub_co_u32" => ir::CarryOp::Sub,
        "v_sub_co_ci_u32" => ir::CarryOp::Subb,
        "v_subrev_co_u32" => ir::CarryOp::SubRev,
        "v_subrev_co_ci_u32" => ir::CarryOp::SubbRev,
        _ => return Err(UNKNOWN_OPCODE),
    };
    let takes_carry = matches!(
        op,
        ir::CarryOp::Addc | ir::CarryOp::Subb | ir::CarryOp::SubbRev
    );
    let (dst, carry_out, src0, src1, carry_in) = match (operands, takes_carry) {
        ([dst, carry_out, src0, src1], false) => (dst, carry_out, src0, src1, None),
        ([dst, carry_out, src0, src1, carry_in], true) => {
            (dst, carry_out, src0, src1, Some(carry_in))
        }
        _ => return Err("unsupported operand count"),
    };
    let e32 = opcode.ends_with("_e32");
    let mask = |operand: &Operand| match (e32, operand) {
        (true, Operand::VccLo) => Ok(LaneMask::Vcc),
        (true, _) => Err("expected vcc_lo as an e32 carry"),
        (false, _) => lane_mask(operand).ok_or("expected vcc_lo or an SGPR as a carry"),
    };
    let carry_out = match (e32, carry_out) {
        (false, Operand::Null) => None,
        _ => Some(mask(carry_out)?),
    };
    Ok(LoweredInstr::CarryOp32 {
        op,
        dst: vgpr(dst).ok_or("expected one destination VGPR")?,
        carry_out,
        src0: bin_op_source(src0).ok_or("expected a VGPR, an SGPR or a constant first source")?,
        src1: bin_op_source(src1).ok_or("expected a VGPR, an SGPR or a constant second source")?,
        carry_in: carry_in.map(mask).transpose()?,
    })
}

fn lower_bin_op(op: ir::BinOp, operands: &[Operand]) -> Result<LoweredInstr, &'static str> {
    let [dst, src0, src1] = operands else {
        return Err("unsupported operand count");
    };
    Ok(LoweredInstr::BinOp {
        op,
        dst: vgpr(dst).ok_or("expected one destination VGPR")?,
        src0: bin_op_source(src0).ok_or("expected a VGPR, an SGPR or a constant first source")?,
        src1: bin_op_source(src1).ok_or("expected a VGPR, an SGPR or a constant second source")?,
    })
}

/// The encoding takes one even and one odd destination, so the two writes never meet.
fn lower_dual(first: &Instruction, second: &Instruction) -> Result<LoweredInstr, &'static str> {
    let halves = [lower_dual_half(first)?, lower_dual_half(second)?];
    if halves[0].dst().0 % 2 == halves[1].dst().0 % 2 {
        return Err("one dst register must be even and the other odd");
    }
    Ok(LoweredInstr::Dual { halves })
}

/// A half of a dual instruction is lowered as the single instruction it stands for.
fn lower_dual_half(half: &Instruction) -> Result<DualHalf, &'static str> {
    let single = match half.opcode.as_str() {
        "v_dual_mov_b32" => lower_unary_op(ir::UnaryOp::Mov32, &half.operands)?,
        "v_dual_lshlrev_b32" => lower_bin_op(ir::BinOp::LShlRev32, &half.operands)?,
        "v_dual_add_f32" => lower_bin_op(ir::BinOp::AddF32, &half.operands)?,
        "v_dual_sub_f32" => lower_bin_op(ir::BinOp::SubF32, &half.operands)?,
        "v_dual_subrev_f32" => lower_bin_op(ir::BinOp::SubRevF32, &half.operands)?,
        "v_dual_mul_f32" => lower_bin_op(ir::BinOp::MulF32, &half.operands)?,
        "v_dual_min_num_f32" => lower_bin_op(ir::BinOp::MinF32, &half.operands)?,
        "v_dual_max_num_f32" => lower_bin_op(ir::BinOp::MaxF32, &half.operands)?,
        "v_dual_fmac_f32" => lower_fmac(&half.operands)?,
        _ => return Err(UNKNOWN_OPCODE),
    };
    match single {
        LoweredInstr::UnaryOp { op, dst, src } => Ok(DualHalf::Unary { op, dst, src }),
        LoweredInstr::BinOp {
            op,
            dst,
            src0,
            src1,
        } => Ok(DualHalf::Bin {
            op,
            dst,
            src0,
            src1,
        }),
        LoweredInstr::FmacF32 { dst, src0, src1 } => Ok(DualHalf::FmacF32 { dst, src0, src1 }),
        _ => Err(UNKNOWN_OPCODE),
    }
}

fn lower_cmp(op: ir::CmpOp, operands: &[Operand]) -> Result<LoweredInstr, &'static str> {
    let [vcc, src0, src1] = operands else {
        return Err("unsupported operand count");
    };
    expect_vcc(vcc)?;
    Ok(LoweredInstr::Cmp {
        op,
        src0: bin_op_source(src0)
            .ok_or("expected a VGPR, an SGPR or a 32-bit constant first source")?,
        src1: vgpr(src1).ok_or("expected one VGPR second source")?,
    })
}

#[derive(Debug, Clone, Copy)]
enum Encoding {
    E32,
    E64,
}

/// `v_cmp_{lt,eq,le,gt,ne,ge}_{i64,u64}_{e32,e64}`.
fn cmp64_opcode(mnemonic: &str) -> Option<(ir::CmpPredicate, ir::Signedness, Encoding)> {
    let mut parts = mnemonic.strip_prefix("v_cmp_")?.split('_');
    let op = match parts.next()? {
        "lt" => ir::CmpPredicate::Lt,
        "eq" => ir::CmpPredicate::Eq,
        "le" => ir::CmpPredicate::Le,
        "gt" => ir::CmpPredicate::Gt,
        "ne" => ir::CmpPredicate::Ne,
        "ge" => ir::CmpPredicate::Ge,
        _ => return None,
    };
    let signedness = match parts.next()? {
        "i64" => ir::Signedness::Signed,
        "u64" => ir::Signedness::Unsigned,
        _ => return None,
    };
    let encoding = match parts.next()? {
        "e32" => Encoding::E32,
        "e64" => Encoding::E64,
        _ => return None,
    };
    parts.next().is_none().then_some((op, signedness, encoding))
}

fn lower_cmp64(mnemonic: &str, operands: &[Operand]) -> Result<LoweredInstr, &'static str> {
    let (op, signedness, encoding) = cmp64_opcode(mnemonic).ok_or("unsupported instruction")?;
    let [dst, src0, src1] = operands else {
        return Err("unsupported operand count");
    };
    let (dst, src0, src1) = match encoding {
        // An e32 comparison writes VCC, and its second source must be a VGPR pair.
        Encoding::E32 => {
            expect_vcc(dst)?;
            let src1 = vgprs::<2>(src1).ok_or("expected a VGPR second source pair")?;
            (
                LaneMask::Vcc,
                source_words(src0, signedness)?,
                src1.map(Vop3Src::Vgpr),
            )
        }
        // An e64 comparison writes VCC or an SGPR, and either source may be a constant.
        Encoding::E64 => (
            lane_mask(dst).ok_or("expected vcc_lo or an SGPR destination")?,
            source_words(src0, signedness)?,
            source_words(src1, signedness)?,
        ),
    };
    Ok(LoweredInstr::Cmp64 {
        op,
        signedness,
        dst,
        src0,
        src1,
    })
}

fn lower_cmp_e64(op: ir::CmpOp, operands: &[Operand]) -> Result<LoweredInstr, &'static str> {
    let [dst, src0, src1] = operands else {
        return Err("unsupported operand count");
    };
    Ok(LoweredInstr::CmpE64 {
        op,
        dst: lane_mask(dst).ok_or("expected vcc_lo or an SGPR destination")?,
        src0: bin_op_source(src0).ok_or("expected a VGPR, an SGPR or a constant first source")?,
        src1: bin_op_source(src1).ok_or("expected a VGPR, an SGPR or a constant second source")?,
    })
}

/// An e32 comparison writes, and `v_cndmask_b32_e32` reads, VCC implicitly; Clang still prints
/// it, as `vcc_lo` for a wave of 32 lanes.
fn expect_vcc(operand: &Operand) -> Result<(), &'static str> {
    match operand {
        Operand::VccLo => Ok(()),
        _ => Err("expected vcc_lo"),
    }
}

fn scalar_dst(operand: &Operand) -> Result<ScalarDst, &'static str> {
    match operand {
        Operand::VccLo => Ok(ScalarDst::Vcc),
        _ => sgpr(operand)
            .map(ScalarDst::Sgpr)
            .ok_or("expected an SGPR or vcc_lo destination"),
    }
}

fn lane_mask(operand: &Operand) -> Option<LaneMask> {
    match operand {
        Operand::VccLo => Some(LaneMask::Vcc),
        _ => sgpr(operand).map(LaneMask::Sgpr),
    }
}

/// `dst = src0 * src1 + dst`: only the first source can name an SGPR or a constant.
fn lower_fmac(operands: &[Operand]) -> Result<LoweredInstr, &'static str> {
    let [dst, src0, src1] = operands else {
        return Err("unsupported operand count");
    };
    Ok(LoweredInstr::FmacF32 {
        dst: vgpr(dst).ok_or("expected one destination VGPR")?,
        src0: bin_op_source(src0)
            .ok_or("expected a VGPR, an SGPR or a 32-bit constant first source")?,
        src1: vgpr(src1).ok_or("expected one VGPR second source")?,
    })
}

fn lower_unary_op(op: ir::UnaryOp, operands: &[Operand]) -> Result<LoweredInstr, &'static str> {
    let [dst, src] = operands else {
        return Err("unsupported operand count");
    };
    Ok(LoweredInstr::UnaryOp {
        op,
        dst: vgpr(dst).ok_or("expected one destination VGPR")?,
        src: bin_op_source(src)
            .ok_or("expected a VGPR, an SGPR or a 32-bit constant first source")?,
    })
}

/// From GFX10 on, a VOP3 source is a register, an inline constant or a 32-bit literal.
fn lower_ternary_op(op: ir::TernaryOp, operands: &[Operand]) -> Result<LoweredInstr, &'static str> {
    let [dst, src0, src1, src2] = operands else {
        return Err("unsupported operand count");
    };
    let srcs = [
        bin_op_source(src0).ok_or("expected a VGPR, an SGPR or a constant first source")?,
        bin_op_source(src1).ok_or("expected a VGPR, an SGPR or a constant second source")?,
        bin_op_source(src2).ok_or("expected a VGPR, an SGPR or a constant third source")?,
    ];
    Ok(LoweredInstr::TernaryOp {
        op,
        dst: vgpr(dst).ok_or("expected one destination VGPR")?,
        srcs,
    })
}

/// Clang writes the count of an align as a low half, `v3.l`, which holds every bit of the
/// count that is read: the count lowers as the whole register.
fn lower_align(op: ir::TernaryOp, operands: &[Operand]) -> Result<LoweredInstr, &'static str> {
    let mut operands = operands.to_vec();
    if let Some(Operand::LowHalf(index)) = operands.get(3) {
        operands[3] = Operand::Reg {
            file: RegFile::Vector,
            first: *index,
            last: *index,
        };
    }
    lower_ternary_op(op, &operands)
}

/// Global offsets are signed 24-bit from GFX12 on (LLVM's `validateFlatOffset`).
fn global_address(
    vaddr: &Operand,
    saddr: &Operand,
    offset: &[Operand],
) -> Result<GlobalAddress, &'static str> {
    let offset = match offset {
        [] => 0,
        [Operand::Offset(offset)] => i32::try_from(*offset)
            .ok()
            .filter(|offset| (-0x80_0000..=0x7f_ffff).contains(offset))
            .ok_or("expected a signed 24-bit byte offset")?,
        _ => return Err("unsupported operand count"),
    };
    let base = match saddr {
        Operand::Off => ir::GlobalBase::Vector(vgprs(vaddr).ok_or("expected a VGPR address pair")?),
        _ => ir::GlobalBase::Scalar {
            vaddr: vgpr(vaddr).ok_or("expected one address VGPR")?,
            saddr: sgprs(saddr).ok_or("expected an aligned SGPR base pair")?,
        },
    };
    Ok(GlobalAddress { base, offset })
}

/// Only the raw form is supported: `off` or a VGPR with `offen`, an SGPR or `null` scalar
/// offset, and an optional 23-bit immediate (LLVM's `isLegalMUBUFImmOffset`).
fn buffer_address(
    vaddr: &Operand,
    rsrc: &Operand,
    soffset: &Operand,
    modifiers: &[Operand],
) -> Result<BufferAddress, &'static str> {
    let soffset = match soffset {
        Operand::Null => ScalarSrc::Const(0),
        _ => ScalarSrc::Sgpr(sgpr(soffset).ok_or("expected an SGPR or null scalar offset")?),
    };

    let offset = |offset: &i64| {
        BufferImmOffset::new(*offset).ok_or("expected an unsigned 23-bit byte offset")
    };
    let lane_offset = || vgpr(vaddr).map(Some).ok_or("expected one offset VGPR");
    let (vgpr_offset, imm_offset) = match (vaddr, modifiers) {
        (Operand::Off, []) => (None, BufferImmOffset::ZERO),
        (Operand::Off, [Operand::Offset(imm)]) => (None, offset(imm)?),
        (_, [Operand::Offen]) => (lane_offset()?, BufferImmOffset::ZERO),
        (_, [Operand::Offen, Operand::Offset(imm)]) => (lane_offset()?, offset(imm)?),
        _ => return Err("expected `off`, or a VGPR with offen, and an optional byte offset"),
    };

    Ok(BufferAddress {
        vgpr_offset,
        rsrc: sgprs(rsrc).ok_or("expected an aligned four-SGPR buffer resource")?,
        soffset,
        imm_offset,
    })
}

/// RDNA 4's S_WAIT_LOADCNT_DSCNT reads the load count in SIMM16[13:8] and the LDS count in
/// SIMM16[5:0]; a value with another bit set is not modeled.
fn lower_loadcnt_dscnt(counts: &Operand) -> Result<LoweredInstr, &'static str> {
    let counts = immediate(counts, 0x3f3f)
        .filter(|counts| counts & 0xc0 == 0)
        .ok_or("unsupported wait counter or value")?;
    Ok(LoweredInstr::WaitCnt {
        loadcnt: Some((counts >> 8) as u8),
        dscnt: Some((counts & 0x3f) as u8),
        kmcnt: None,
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
    vgprs(operand).map(|[reg]| reg)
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

/// A source: a 32-bit literal is its bits, as an inline constant is.
fn bin_op_source(operand: &Operand) -> Option<Vop3Src> {
    constant(operand)
        .map(Vop3Src::Inline)
        .or_else(|| vgpr(operand).map(Vop3Src::Vgpr))
        .or_else(|| scalar_register(operand).map(Vop3Src::Sgpr))
}

/// A VGPR pair's or an aligned SGPR pair's words, low first.
fn pair_words(operand: &Operand) -> Option<[Vop3Src; 2]> {
    vgprs::<2>(operand)
        .map(|pair| pair.map(Vop3Src::Vgpr))
        .or_else(|| sgprs::<2>(operand).map(|pair| pair.map(Vop3Src::Sgpr)))
}

/// A 64-bit constant's two words, low first.
fn constant_words(value: i64) -> [Vop3Src; 2] {
    [value as u32, (value >> 32) as u32].map(Vop3Src::Inline)
}

/// A 64-bit source's words: a register pair or a constant. An inline integer sign-extends; a
/// 32-bit literal sign-extends in a signed comparison and zero-extends in an unsigned one
/// (RDNA 4 ISA §4.1).
fn source_words(
    operand: &Operand,
    signedness: ir::Signedness,
) -> Result<[Vop3Src; 2], &'static str> {
    match (operand, word(operand), signedness) {
        (Operand::Imm(value), ..) if (-16..=64).contains(value) => Ok(constant_words(*value)),
        (_, Some(bits), ir::Signedness::Signed) => Ok(constant_words(i64::from(bits as i32))),
        (_, Some(bits), ir::Signedness::Unsigned) => Ok(constant_words(i64::from(bits))),
        _ => pair_words(operand).ok_or("expected a register pair or a 32-bit constant"),
    }
}

/// A scalar register an instruction reads: an SGPR, or ttmp7 or ttmp9.
fn scalar_register(operand: &Operand) -> Option<Sgpr> {
    match operand {
        Operand::Ttmp(7) => Some(Sgpr::TTMP7),
        Operand::Ttmp(9) => Some(Sgpr::TTMP9),
        _ => sgpr(operand),
    }
}

/// A 32-bit literal or an inline constant, as the 32 bits of the operand.
fn constant(operand: &Operand) -> Option<u32> {
    match operand {
        Operand::InlineFloat(bits) => Some(*bits),
        _ => word(operand),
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

/// `s_movk_i32`'s 16-bit immediate, sign-extended to 32 bits; the assembly may print it unsigned.
fn simm16(operand: &Operand) -> Option<u32> {
    match operand {
        Operand::Imm(value) if (-0x8000..=0xffff).contains(value) => {
            Some(i32::from(*value as u16 as i16) as u32)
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
                        base: ir::GlobalBase::Scalar {
                            vaddr: Vgpr(0),
                            saddr: pointers,
                        },
                        offset: 0,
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
                        base: ir::GlobalBase::Scalar {
                            vaddr: Vgpr(0),
                            saddr: [Sgpr(2), Sgpr(3)],
                        },
                        offset: 0,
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
    fn lowers_an_address_in_a_vgpr_pair() {
        let with = |from: &str, to: &str| COPY.replace(from, to);
        let load = "global_load_b32 v1, v0, s[0:1]";
        let through = |low| GlobalAddress {
            base: ir::GlobalBase::Vector([Vgpr(low), Vgpr(low + 1)]),
            offset: -4,
        };

        // A pair may start at an odd register.
        let source = with(load, "global_load_b32 v1, v[3:4], off offset:-4");
        let source = source.replace("v0, v1, s[2:3]", "v[2:3], v1, off offset:-4");
        let lowered = lower(&source).unwrap();
        let instructions = lowered.instructions.as_slice();
        let loaded = GlobalLoad {
            dst: GlobalLoadDst::B32(Vgpr(1)),
            address: through(3),
        };
        let stored = GlobalStore {
            src: GlobalStoreSrc::B32(Vgpr(1)),
            address: through(2),
        };
        assert_eq!([&instructions[3], &instructions[5]], [&loaded, &stored]);

        let opcode = || "global_load_b32".to_string();
        let single = instruction_error(&with(load, "global_load_b32 v1, v0, off"));
        assert_eq!(single, (3, opcode(), "expected a VGPR address pair"));
        let based = instruction_error(&with(load, "global_load_b32 v1, v[2:3], s[0:1]"));
        assert_eq!(based, (3, opcode(), "expected one address VGPR"));
    }

    #[test]
    fn lowers_a_buffer_load() {
        let with = |line: &str| COPY.replace("global_load_b32 v1, v0, s[0:1]", line);
        let lowered = |line: &str| lower(&with(line)).unwrap().instructions.as_slice()[3].clone();
        let load = |dst, vgpr_offset, soffset, offset| BufferLoad {
            dst,
            address: BufferAddress {
                vgpr_offset,
                rsrc: [Sgpr(4), Sgpr(5), Sgpr(6), Sgpr(7)],
                soffset,
                imm_offset: BufferImmOffset::new(offset).unwrap(),
            },
        };

        // `null` is a scalar offset of zero, and `off` stands for no per-lane offset.
        let word = BufferLoadDst::B32(Vgpr(1));
        let per_lane = load(word, Some(Vgpr(0)), ScalarSrc::Const(0), 0);
        assert_eq!(
            lowered("buffer_load_b32 v1, v0, s[4:7], null offen"),
            per_lane
        );
        let shared = load(word, None, ScalarSrc::Sgpr(Sgpr(8)), 0x7f_ffff);
        let line = "buffer_load_b32 v1, off, s[4:7], s8 offset:0x7fffff";
        assert_eq!(lowered(line), shared);
        // A 16-bit load has the same address.
        let half = BufferLoadDst::U16(Vgpr(1));
        let element = load(half, Some(Vgpr(0)), ScalarSrc::Const(0), 0);
        assert_eq!(
            lowered("buffer_load_u16 v1, v0, s[4:7], null offen"),
            element
        );

        let error = |line: &str| instruction_error(&with(line)).2;
        let count = "unsupported operand count";
        assert_eq!(error("buffer_load_u16 v1, v0, s[4:7]"), count);
        let form = "expected `off`, or a VGPR with offen, and an optional byte offset";
        assert_eq!(error("buffer_load_b32 v1, v0, s[4:7], null"), form);
        assert_eq!(error("buffer_load_b32 v1, v0, s[4:7], null offset:8"), form);
        let lane = "expected one offset VGPR";
        assert_eq!(error("buffer_load_b32 v1, off, s[4:7], null offen"), lane);
        let offset = "expected an unsigned 23-bit byte offset";
        assert_eq!(
            error("buffer_load_b32 v1, off, s[4:7], null offset:0x800000"),
            offset
        );
        let scalar = "expected an SGPR or null scalar offset";
        assert_eq!(error("buffer_load_b32 v1, off, s[4:7], 0"), scalar);
        let resource = "expected an aligned four-SGPR buffer resource";
        assert_eq!(error("buffer_load_b32 v1, off, s[5:8], null"), resource);
    }

    #[test]
    fn lowers_a_buffer_store() {
        let with = |line: &str| COPY.replace("global_store_b32 v0, v1, s[2:3]", line);
        let line = "buffer_store_b16 v1, v0, s[4:7], s8 offen offset:2";
        let lowered = lower(&with(line)).unwrap().instructions.as_slice()[5].clone();
        let store = BufferStore {
            src: BufferStoreSrc::B16(Vgpr(1)),
            address: BufferAddress {
                vgpr_offset: Some(Vgpr(0)),
                rsrc: [Sgpr(4), Sgpr(5), Sgpr(6), Sgpr(7)],
                soffset: ScalarSrc::Sgpr(Sgpr(8)),
                imm_offset: BufferImmOffset::new(2).unwrap(),
            },
        };
        assert_eq!(lowered, store);

        let error = |line: &str| instruction_error(&with(line)).2;
        let source = "expected one source VGPR";
        assert_eq!(error("buffer_store_b16 s1, v0, s[4:7], null offen"), source);
        let count = "unsupported operand count";
        assert_eq!(error("buffer_store_b16 v1, v0, s[4:7]"), count);
    }

    #[test]
    fn lowers_a_dual_instruction_into_two_halves() {
        let shift = "v_lshlrev_b32_e32 v0, 2, v0";
        let dual = |line: &str| COPY.replace(shift, line);

        let kernel = lower(&dual(
            "v_dual_mov_b32 v1, 1.0 :: v_dual_lshlrev_b32 v0, 2, v0",
        ))
        .unwrap();
        let halves = [
            DualHalf::Unary {
                op: ir::UnaryOp::Mov32,
                dst: Vgpr(1),
                src: Vop3Src::Inline(1.0f32.to_bits()),
            },
            DualHalf::Bin {
                op: ir::BinOp::LShlRev32,
                dst: Vgpr(0),
                src0: Vop3Src::Inline(2),
                src1: Vop3Src::Vgpr(Vgpr(0)),
            },
        ];
        assert_eq!(kernel.instructions.as_slice()[1], Dual { halves });

        // A multiply half is the single v_mul_f32.
        let mul = "v_dual_mul_f32 v3, v2, v1 :: v_dual_lshlrev_b32 v0, 4, v0";
        let Dual { halves } = lower(&dual(mul)).unwrap().instructions.as_slice()[1] else {
            panic!("expected a dual instruction");
        };
        let expected = DualHalf::Bin {
            op: ir::BinOp::MulF32,
            dst: Vgpr(3),
            src0: Vop3Src::Vgpr(Vgpr(2)),
            src1: Vop3Src::Vgpr(Vgpr(1)),
        };
        assert_eq!(halves[0], expected);

        // An accumulate half is the single v_fmac_f32.
        let fmac = "v_dual_fmac_f32 v1, v2, v10 :: v_dual_lshlrev_b32 v0, 2, v0";
        let Dual { halves } = lower(&dual(fmac)).unwrap().instructions.as_slice()[1] else {
            panic!("expected a dual instruction");
        };
        let expected = DualHalf::FmacF32 {
            dst: Vgpr(1),
            src0: Vop3Src::Vgpr(Vgpr(2)),
            src1: Vgpr(10),
        };
        assert_eq!(halves[0], expected);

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
    fn lowers_a_float_half_as_its_single_instruction() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let pairs = [
            ("v_dual_add_f32", "v_add_f32_e32"),
            ("v_dual_sub_f32", "v_sub_f32_e32"),
            ("v_dual_subrev_f32", "v_subrev_f32_e32"),
            ("v_dual_min_num_f32", "v_min_num_f32_e32"),
            ("v_dual_max_num_f32", "v_max_num_f32_e32"),
        ];

        for (half, single) in pairs {
            let dual = with(&format!("{half} v3, 2.0, v1 :: v_dual_mov_b32 v0, 0"));
            let Dual { halves } = lower(&dual).unwrap().instructions.as_slice()[1] else {
                panic!("expected a dual instruction");
            };
            let single = with(&format!("{single} v3, 2.0, v1"));
            let LoweredInstr::BinOp {
                op,
                dst,
                src0,
                src1,
            } = lower(&single).unwrap().instructions.as_slice()[1]
            else {
                panic!("expected a two-source operation");
            };
            let expected = DualHalf::Bin {
                op,
                dst,
                src0,
                src1,
            };
            assert_eq!(halves[0], expected, "{half}");
        }
    }

    #[test]
    fn lowers_the_lds_instructions_and_their_waits() {
        let shift = "v_lshlrev_b32_e32 v0, 2, v0";
        let lines = [
            "ds_store_b32 v1, v2",
            "ds_load_b32 v3, v0 offset:8",
            "ds_bpermute_b32 v4, v3, v1 offset:4",
            "s_wait_dscnt 0x1",
            "s_wait_loadcnt_dscnt 0x203",
        ];
        let kernel = lower(&COPY.replace(shift, &lines.join("\n\t"))).unwrap();
        let wait = |loadcnt, dscnt| WaitCnt {
            loadcnt,
            dscnt,
            kmcnt: None,
        };

        let expected = [
            DsStore {
                addr: Vgpr(1),
                offset: 0,
                data: DsStoreData::B32(Vgpr(2)),
            },
            DsLoad {
                dst: DsLoadDst::B32(Vgpr(3)),
                addr: Vgpr(0),
                offset: 8,
            },
            DsBPermute {
                dst: Vgpr(4),
                addr: Vgpr(3),
                src: Vgpr(1),
                offset: 4,
            },
            wait(None, Some(1)),
            wait(Some(2), Some(3)),
        ];
        assert_eq!(kernel.instructions.as_slice()[1..6], expected);

        // A combined wait with a bit outside its two counts.
        let wide = COPY.replace(shift, "s_wait_loadcnt_dscnt 0x40");
        let reason = "unsupported wait counter or value";
        assert_eq!(
            instruction_error(&wide),
            (1, "s_wait_loadcnt_dscnt".into(), reason)
        );
    }

    #[test]
    fn lowers_the_two_instructions_of_the_workgroup_barrier() {
        let with = |lines: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", lines);
        let error = |lines: &str| instruction_error(&with(lines));

        // The wave runs on between its signal and its wait.
        let apart = "s_barrier_signal -1\n\ts_clause 0x0\n\ts_barrier_wait -1";
        let kernel = lower(&with(apart)).unwrap();
        let expected = [BarrierSignal, Clause, BarrierWait];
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
    fn lowers_a_comparison_that_writes_vcc() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let error = |line: &str| instruction_error(&with(line));

        let kernel = lower(&with("v_cmp_gt_f32_e32 vcc_lo, 0xc2fc0000, v1")).unwrap();
        let compare = Cmp {
            op: ir::CmpOp::GtF32,
            src0: Vop3Src::Inline(0xc2fc_0000),
            src1: Vgpr(1),
        };
        assert_eq!(kernel.instructions.as_slice()[1], compare);

        let kernel = lower(&with("v_cmp_lt_f32_e32 vcc_lo, 0x42aeac50, v1")).unwrap();
        let less = Cmp {
            op: ir::CmpOp::LtF32,
            src0: Vop3Src::Inline(0x42ae_ac50),
            src1: Vgpr(1),
        };
        assert_eq!(kernel.instructions.as_slice()[1], less);

        let kernel = lower(&with("v_cmp_le_f32_e32 vcc_lo, 0, v1")).unwrap();
        let at_most = Cmp {
            op: ir::CmpOp::LeF32,
            src0: Vop3Src::Inline(0),
            src1: Vgpr(1),
        };
        assert_eq!(kernel.instructions.as_slice()[1], at_most);

        let floats = [
            ("eq", ir::CmpOp::EqF32),
            ("lg", ir::CmpOp::LgF32),
            ("ge", ir::CmpOp::GeF32),
            // A negated comparison is the opposite ordered one.
            ("nge", ir::CmpOp::LtF32),
            ("nlg", ir::CmpOp::EqF32),
            ("ngt", ir::CmpOp::LeF32),
            ("nle", ir::CmpOp::GtF32),
            ("neq", ir::CmpOp::LgF32),
            ("nlt", ir::CmpOp::GeF32),
        ];
        for (name, op) in floats {
            let kernel = lower(&with(&format!("v_cmp_{name}_f32_e32 vcc_lo, v2, v1"))).unwrap();
            let float = Cmp {
                op,
                src0: Vop3Src::Vgpr(Vgpr(2)),
                src1: Vgpr(1),
            };
            assert_eq!(kernel.instructions.as_slice()[1], float);
        }

        // The e32 form writes VCC and takes a VGPR as its second source.
        let opcode = || "v_cmp_gt_f32_e32".to_string();
        let to_sgpr = error("v_cmp_gt_f32_e32 s2, v0, v1");
        assert_eq!(to_sgpr, (1, opcode(), "expected vcc_lo"));
        let scalar = error("v_cmp_gt_f32_e32 vcc_lo, v0, s3");
        assert_eq!(scalar, (1, opcode(), "expected one VGPR second source"));
    }

    #[test]
    fn lowers_a_comparison_into_vcc_or_an_sgpr() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let compare = |op, dst| CmpE64 {
            op,
            dst,
            src0: Vop3Src::Vgpr(Vgpr(2)),
            src1: Vop3Src::Vgpr(Vgpr(1)),
        };

        let kernel = lower(&with("v_cmp_eq_u32_e64 s2, v2, v1")).unwrap();
        let equal = compare(ir::CmpOp::EqU32, LaneMask::Sgpr(Sgpr(2)));
        assert_eq!(kernel.instructions.as_slice()[1], equal);

        let kernel = lower(&with("v_cmp_ne_u32_e64 vcc_lo, v2, v1")).unwrap();
        let differ = compare(ir::CmpOp::NeU32, LaneMask::Vcc);
        assert_eq!(kernel.instructions.as_slice()[1], differ);

        // A float comparison, with a constant as its second source.
        let floats = [
            ("lt", ir::CmpOp::LtF32),
            ("eq", ir::CmpOp::EqF32),
            ("le", ir::CmpOp::LeF32),
            ("gt", ir::CmpOp::GtF32),
            ("lg", ir::CmpOp::LgF32),
            ("ge", ir::CmpOp::GeF32),
            // A negated comparison is the opposite ordered one.
            ("nge", ir::CmpOp::LtF32),
            ("nlg", ir::CmpOp::EqF32),
            ("ngt", ir::CmpOp::LeF32),
            ("nle", ir::CmpOp::GtF32),
            ("neq", ir::CmpOp::LgF32),
            ("nlt", ir::CmpOp::GeF32),
        ];
        for (name, op) in floats {
            let kernel = lower(&with(&format!("v_cmp_{name}_f32_e64 s2, v1, 4.0"))).unwrap();
            let float = CmpE64 {
                op,
                dst: LaneMask::Sgpr(Sgpr(2)),
                src0: Vop3Src::Vgpr(Vgpr(1)),
                src1: Vop3Src::Inline(0x4080_0000),
            };
            assert_eq!(kernel.instructions.as_slice()[1], float);
        }

        // A wave of 32 lanes has no mask in an SGPR pair.
        let in_pair = instruction_error(&with("v_cmp_eq_u32_e64 s[2:3], v2, v1"));
        let reason = "expected vcc_lo or an SGPR destination";
        assert_eq!(in_pair, (1, "v_cmp_eq_u32_e64".into(), reason));
    }

    #[test]
    fn lowers_a_64_bit_comparison() {
        use ir::{CmpPredicate::*, Signedness::*};
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let lowered = |line: &str| lower(&with(line)).unwrap().instructions.as_slice()[1].clone();
        let vgprs = |first| [first, first + 1].map(|reg| Vop3Src::Vgpr(Vgpr(reg)));
        let constant = |low, high| [low, high].map(Vop3Src::Inline);

        let predicates = [
            ("lt", Lt),
            ("eq", Eq),
            ("le", Le),
            ("gt", Gt),
            ("ne", Ne),
            ("ge", Ge),
        ];
        for (name, op) in predicates {
            for (kind, signedness) in [("i64", Signed), ("u64", Unsigned)] {
                let compare = |dst, src0, src1| Cmp64 {
                    op,
                    signedness,
                    dst,
                    src0,
                    src1,
                };
                let e32 = lowered(&format!("v_cmp_{name}_{kind}_e32 vcc_lo, v[3:4], v[1:2]"));
                assert_eq!(e32, compare(LaneMask::Vcc, vgprs(3), vgprs(1)));
                let e64 = lowered(&format!("v_cmp_{name}_{kind}_e64 s2, v[1:2], 0"));
                let mask = LaneMask::Sgpr(Sgpr(2));
                assert_eq!(e64, compare(mask, vgprs(1), constant(0, 0)));
            }
        }

        // A source is also an aligned SGPR pair, and a VGPR pair may start at an odd register.
        let Cmp64 {
            dst, src0, src1, ..
        } = lowered("v_cmp_gt_u64_e64 vcc_lo, v[5:6], s[8:9]")
        else {
            panic!("expected a 64-bit comparison");
        };
        let scalars = [8, 9].map(|reg| Vop3Src::Sgpr(Sgpr(reg)));
        assert_eq!((dst, src0, src1), (LaneMask::Vcc, vgprs(5), scalars));

        // An inline integer sign-extends; a literal does so only in a signed comparison.
        let sources = |line: &str| match lowered(line) {
            Cmp64 { src0, src1, .. } => (src0, src1),
            other => panic!("expected a 64-bit comparison, found {other:?}"),
        };
        let widened = [
            ("i64", "-16", constant(0xffff_fff0, u32::MAX)),
            ("u64", "-16", constant(0xffff_fff0, u32::MAX)),
            ("i64", "-17", constant(0xffff_ffef, u32::MAX)),
            ("u64", "-17", constant(0xffff_ffef, 0)),
            ("i64", "0xfffffff0", constant(0xffff_fff0, u32::MAX)),
            ("u64", "0xfffffff0", constant(0xffff_fff0, 0)),
            ("i64", "0x12345678", constant(0x1234_5678, 0)),
            ("u64", "0x12345678", constant(0x1234_5678, 0)),
        ];
        for (kind, text, words) in widened {
            let e32 = format!("v_cmp_lt_{kind}_e32 vcc_lo, {text}, v[1:2]");
            assert_eq!(sources(&e32).0, words, "{e32}");
            let e64 = format!("v_cmp_lt_{kind}_e64 s2, v[1:2], {text}");
            assert_eq!(sources(&e64).1, words, "{e64}");
        }

        let error = |line: &str| instruction_error(&with(line)).2;
        // The e32 form writes VCC and takes a VGPR pair as its second source.
        let to_sgpr = error("v_cmp_lt_i64_e32 s2, v[3:4], v[1:2]");
        assert_eq!(to_sgpr, "expected vcc_lo");
        let constant_second = error("v_cmp_lt_i64_e32 vcc_lo, v[3:4], 0");
        assert_eq!(constant_second, "expected a VGPR second source pair");
        // A wave of 32 lanes has no mask in an SGPR pair.
        let in_pair = error("v_cmp_lt_i64_e64 s[2:3], v[3:4], v[1:2]");
        assert_eq!(in_pair, "expected vcc_lo or an SGPR destination");

        let source = "expected a register pair or a 32-bit constant";
        for operand in ["v1", "s[5:6]", "1.0", "0x100000000", "-0x80000001"] {
            let line = format!("v_cmp_lt_i64_e64 s2, v[3:4], {operand}");
            assert_eq!(error(&line), source, "{line}");
        }
        let count = error("v_cmp_lt_i64_e64 s2, v[3:4]");
        assert_eq!(count, "unsupported operand count");
    }

    #[test]
    fn lowers_ldexp_with_a_literal_exponent() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);

        let kernel = lower(&with("v_ldexp_f32 v1, v1, 0xffffffc0")).unwrap();
        let ldexp = LdexpF32 {
            dst: Vgpr(1),
            src0: Vop3Src::Vgpr(Vgpr(1)),
            src1: Vop3Src::Inline(0xffff_ffc0),
        };
        assert_eq!(kernel.instructions.as_slice()[1], ldexp);

        let count = instruction_error(&with("v_ldexp_f32 v1, v1"));
        assert_eq!(
            count,
            (1, "v_ldexp_f32".into(), "unsupported operand count")
        );
    }

    #[test]
    fn lowers_an_align_count_written_as_a_low_half() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);

        let half = lower(&with("v_alignbit_b32 v1, v2, v3, v4.l")).unwrap();
        let whole = lower(&with("v_alignbit_b32 v1, v2, v3, v4")).unwrap();
        assert_eq!(
            half.instructions.as_slice()[1],
            whole.instructions.as_slice()[1]
        );
        assert!(lower(&with("v_alignbyte_b32 v1, v2, v3, v4.l")).is_ok());

        // No other source is written as a half.
        let source = instruction_error(&with("v_alignbit_b32 v1, v2.l, v3, v4"));
        let reason = "expected a VGPR, an SGPR or a constant first source";
        assert_eq!(source, (1, "v_alignbit_b32".into(), reason));
        let other = instruction_error(&with("v_add3_u32 v1, v2, v3, v4.l"));
        let reason = "expected a VGPR, an SGPR or a constant third source";
        assert_eq!(other, (1, "v_add3_u32".into(), reason));
    }

    #[test]
    fn lowers_a_not_in_either_encoding() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let not = |src| UnaryOp {
            op: ir::UnaryOp::Not32,
            dst: Vgpr(1),
            src,
        };

        let kernel = lower(&with("v_not_b32_e32 v1, v2")).unwrap();
        let register = not(Vop3Src::Vgpr(Vgpr(2)));
        assert_eq!(kernel.instructions.as_slice()[1], register);
        let kernel = lower(&with("v_not_b32_e64 v1, 0x87654321")).unwrap();
        let literal = not(Vop3Src::Inline(0x8765_4321));
        assert_eq!(kernel.instructions.as_slice()[1], literal);
    }

    #[test]
    fn lowers_a_select_on_vcc_or_an_sgpr() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);

        let kernel = lower(&with("v_cndmask_b32_e64 v2, 0, 0x42800000, vcc_lo")).unwrap();
        let select = |mask| CndMask32E64 {
            dst: Vgpr(2),
            src0: Vop3Src::Inline(0),
            src1: Vop3Src::Inline(0x4280_0000),
            mask,
        };
        assert_eq!(kernel.instructions.as_slice()[1], select(LaneMask::Vcc));

        // A wave of 32 lanes keeps a mask in one SGPR, not in a pair.
        let kernel = lower(&with("v_cndmask_b32_e64 v2, 0, 0x42800000, s2")).unwrap();
        let in_sgpr = select(LaneMask::Sgpr(Sgpr(2)));
        assert_eq!(kernel.instructions.as_slice()[1], in_sgpr);

        let in_pair = instruction_error(&with("v_cndmask_b32_e64 v2, v0, v1, s[2:3]"));
        let reason = "expected vcc_lo or an SGPR as the mask";
        assert_eq!(in_pair, (1, "v_cndmask_b32_e64".into(), reason));
    }

    #[test]
    fn lowers_a_select_that_reads_vcc() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let error = |line: &str| instruction_error(&with(line));

        let kernel = lower(&with("v_cndmask_b32_e32 v1, v1, v2, vcc_lo")).unwrap();
        let select = CndMask32 {
            dst: Vgpr(1),
            src0: Vop3Src::Vgpr(Vgpr(1)),
            src1: Vgpr(2),
        };
        assert_eq!(kernel.instructions.as_slice()[1], select);

        // The e32 form reads VCC and takes a VGPR as its second source.
        let opcode = || "v_cndmask_b32_e32".to_string();
        let on_sgpr = error("v_cndmask_b32_e32 v1, v1, v2, s2");
        assert_eq!(on_sgpr, (1, opcode(), "expected vcc_lo"));
        let scalar = error("v_cndmask_b32_e32 v1, v1, s3, vcc_lo");
        assert_eq!(scalar, (1, opcode(), "expected one VGPR second source"));
    }

    #[test]
    fn lowers_an_add_with_carry() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let lowered = |line: &str| lower(&with(line)).unwrap().instructions.as_slice()[1].clone();

        let low = CarryOp32 {
            op: ir::CarryOp::Add,
            dst: Vgpr(0),
            carry_out: Some(LaneMask::Sgpr(Sgpr(4))),
            src0: Vop3Src::Sgpr(Sgpr(0)),
            src1: Vop3Src::Vgpr(Vgpr(2)),
            carry_in: None,
        };
        assert_eq!(lowered("v_add_co_u32 v0, s4, s0, v2"), low);

        // `null` discards the carry out.
        let high = CarryOp32 {
            op: ir::CarryOp::Addc,
            dst: Vgpr(1),
            carry_out: None,
            src0: Vop3Src::Sgpr(Sgpr(1)),
            src1: Vop3Src::Inline(0),
            carry_in: Some(LaneMask::Sgpr(Sgpr(4))),
        };
        assert_eq!(lowered("v_add_co_ci_u32_e64 v1, null, s1, 0, s4"), high);
    }

    #[test]
    fn an_e32_carry_is_vcc() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let error = |line: &str| instruction_error(&with(line));
        let opcode = || "v_sub_co_ci_u32_e32".to_string();

        assert!(lower(&with("v_sub_co_ci_u32_e32 v1, vcc_lo, v2, v3, vcc_lo")).is_ok());
        let reason = "expected vcc_lo as an e32 carry";
        let to_sgpr = error("v_sub_co_ci_u32_e32 v1, s2, v2, v3, vcc_lo");
        assert_eq!(to_sgpr, (1, opcode(), reason));
        let discarded = error("v_sub_co_ci_u32_e32 v1, null, v2, v3, vcc_lo");
        assert_eq!(discarded, (1, opcode(), reason));

        let without = error("v_sub_co_ci_u32_e32 v1, vcc_lo, v2, v3");
        assert_eq!(without, (1, opcode(), "unsupported operand count"));
    }

    #[test]
    fn lowers_a_scalar_operation_with_at_most_one_literal() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);

        let kernel = lower(&with("s_and_b32 s2, ttmp7, 0xffff")).unwrap();
        let and = ScalarOp32 {
            op: ir::ScalarOp32::AndB32,
            dst: Sgpr(2),
            src0: ScalarSrc::Sgpr(Sgpr::TTMP7),
            src1: ScalarSrc::Const(0xffff),
        };
        assert_eq!(kernel.instructions.as_slice()[1], and);

        // Two different literals do not fit the encoding; one beside an inline constant does.
        let literals = instruction_error(&with("s_and_b32 s2, 100, 200"));
        let reason = "expected at most one 32-bit literal";
        assert_eq!(literals, (1, "s_and_b32".into(), reason));
        assert!(lower(&with("s_lshr_b32 s2, 0x80000000, 33")).is_ok());
    }

    #[test]
    fn lowers_the_scalar_arithmetic() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let op = |line: &str| match &lower(&with(line)).unwrap().instructions.as_slice()[1] {
            ScalarOp32 { op, .. } => *op,
            other => panic!("expected a scalar operation, not {other:?}"),
        };

        assert_eq!(op("s_add_co_i32 s3, s3, -1"), ir::ScalarOp32::AddI32);
        assert_eq!(op("s_sub_co_i32 s7, 0, s7"), ir::ScalarOp32::SubI32);
        assert_eq!(op("s_mul_i32 s2, s2, s2"), ir::ScalarOp32::MulI32);
        assert_eq!(op("s_mul_hi_i32 s14, s7, s6"), ir::ScalarOp32::MulHiI32);
        assert_eq!(op("s_max_i32 s6, s6, s7"), ir::ScalarOp32::MaxI32);

        assert_eq!(op("s_sub_co_u32 s2, s4, s5"), ir::ScalarOp32::SubU32);
        assert_eq!(op("s_sub_co_ci_u32 s2, s4, s5"), ir::ScalarOp32::SubbU32);
        assert_eq!(op("s_min_i32 s2, s4, s5"), ir::ScalarOp32::MinI32);
        assert_eq!(op("s_min_u32 s2, s4, s5"), ir::ScalarOp32::MinU32);
        assert_eq!(op("s_max_u32 s2, s4, s5"), ir::ScalarOp32::MaxU32);

        for shift in 1..=4 {
            let line = format!("s_lshl{shift}_add_u32 s2, s4, s5");
            assert_eq!(op(&line), ir::ScalarOp32::LShlAddU32(shift));
        }
    }

    #[test]
    fn lowers_an_add_of_a_16_bit_constant_onto_its_destination() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);

        // 0xffff is the 16-bit -1.
        let kernel = lower(&with("s_addk_co_i32 s2, 0xffff")).unwrap();
        let decrement = ScalarOp32 {
            op: ir::ScalarOp32::AddI32,
            dst: Sgpr(2),
            src0: ScalarSrc::Sgpr(Sgpr(2)),
            src1: ScalarSrc::Const(u32::MAX),
        };
        assert_eq!(kernel.instructions.as_slice()[1], decrement);

        let wide = instruction_error(&with("s_addk_co_i32 s2, 0x10000"));
        let reason = "expected a 16-bit integer";
        assert_eq!(wide, (1, "s_addk_co_i32".into(), reason));
        let register = instruction_error(&with("s_addk_co_i32 s2, s3, 1"));
        let count = "unsupported operand count";
        assert_eq!(register, (1, "s_addk_co_i32".into(), count));
    }

    #[test]
    fn lowers_the_scalar_bitwise_operations() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let lowered = |line: &str| lower(&with(line)).unwrap().instructions.as_slice()[1].clone();
        let op = |mnemonic: &str| match lowered(&format!("{mnemonic} s2, s4, s5")) {
            ScalarOp32 { op, .. } => op,
            other => panic!("expected a scalar operation, not {other:?}"),
        };

        assert_eq!(op("s_or_b32"), ir::ScalarOp32::OrB32);
        assert_eq!(op("s_xor_b32"), ir::ScalarOp32::XorB32);
        assert_eq!(op("s_and_not1_b32"), ir::ScalarOp32::AndN2B32);
        assert_eq!(op("s_or_not1_b32"), ir::ScalarOp32::OrN2B32);
        assert_eq!(op("s_nand_b32"), ir::ScalarOp32::NandB32);
        assert_eq!(op("s_nor_b32"), ir::ScalarOp32::NorB32);
        assert_eq!(op("s_xnor_b32"), ir::ScalarOp32::XnorB32);

        // A NOT is the XOR with all ones.
        let not = ScalarOp32 {
            op: ir::ScalarOp32::XorB32,
            dst: Sgpr(2),
            src0: ScalarSrc::Sgpr(Sgpr(4)),
            src1: ScalarSrc::Const(u32::MAX),
        };
        assert_eq!(lowered("s_not_b32 s2, s4"), not);
        let two_sources = instruction_error(&with("s_not_b32 s2, s4, s5"));
        let count = "unsupported operand count";
        assert_eq!(two_sources, (1, "s_not_b32".into(), count));
    }

    #[test]
    fn lowers_a_scalar_comparison_and_a_select_on_scc() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let lowered = |line: &str| lower(&with(line)).unwrap().instructions.as_slice()[1].clone();

        let compare = ScalarCmp {
            op: ir::ScalarCmpOp::LgU32,
            src0: ScalarSrc::Sgpr(Sgpr(3)),
            src1: ScalarSrc::Const(0),
        };
        assert_eq!(lowered("s_cmp_lg_u32 s3, 0"), compare);

        let select = ScalarOp32 {
            op: ir::ScalarOp32::CSelectB32,
            dst: Sgpr(2),
            src0: ScalarSrc::Const(u32::MAX),
            src1: ScalarSrc::Const(0),
        };
        assert_eq!(lowered("s_cselect_b32 s2, -1, 0"), select);

        // A comparison has no destination.
        let with_dst = instruction_error(&with("s_cmp_lg_u32 s2, s3, 0"));
        let count = "unsupported operand count";
        assert_eq!(with_dst, (1, "s_cmp_lg_u32".into(), count));
    }

    #[test]
    fn lowers_the_scalar_comparisons() {
        use ir::ScalarCmpOp::*;
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let op = |mnemonic: &str| {
            let kernel = lower(&with(&format!("{mnemonic} s4, s5"))).unwrap();
            match kernel.instructions.as_slice()[1] {
                ScalarCmp { op, .. } => op,
                ref other => panic!("expected a scalar comparison, not {other:?}"),
            }
        };

        let comparisons = [
            ("s_cmp_lt_i32", LtI32),
            ("s_cmp_eq_i32", EqI32),
            ("s_cmp_le_i32", LeI32),
            ("s_cmp_gt_i32", GtI32),
            ("s_cmp_lg_i32", LgI32),
            ("s_cmp_ge_i32", GeI32),
            ("s_cmp_lt_u32", LtU32),
            ("s_cmp_eq_u32", EqU32),
            ("s_cmp_le_u32", LeU32),
            ("s_cmp_gt_u32", GtU32),
            ("s_cmp_lg_u32", LgU32),
            ("s_cmp_ge_u32", GeU32),
            ("s_bitcmp0_b32", BitCmp0B32),
            ("s_bitcmp1_b32", BitCmp1B32),
        ];
        for (mnemonic, expected) in comparisons {
            assert_eq!(op(mnemonic), expected, "{mnemonic}");
        }
    }

    #[test]
    fn lowers_the_64_bit_scalar_or_and_comparison() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let lowered = |line: &str| lower(&with(line)).unwrap().instructions.as_slice()[1].clone();
        let pair = |first| ScalarSrc64::Sgprs([Sgpr(first), Sgpr(first + 1)]);

        let or = ScalarOp64 {
            op: ir::ScalarOp64::OrB64,
            dst: [Sgpr(12), Sgpr(13)],
            src0: pair(10),
            src1: pair(8),
        };
        assert_eq!(lowered("s_or_b64 s[12:13], s[10:11], s[8:9]"), or);

        // An inline integer sign-extends to 64 bits.
        let compare = ScalarCmp64 {
            op: ir::ScalarCmp64Op::EqU64,
            src0: pair(8),
            src1: ScalarSrc64::Const(u64::MAX),
        };
        assert_eq!(lowered("s_cmp_eq_u64 s[8:9], -1"), compare);

        // Zero and sign extension disagree on a literal whose sign bit is set.
        let literal = instruction_error(&with("s_cmp_eq_u64 s[8:9], 0x80000000"));
        let source = "expected an SGPR pair or a constant with a defined 64-bit extension";
        assert_eq!(literal, (1, "s_cmp_eq_u64".into(), source));

        let odd = instruction_error(&with("s_or_b64 s[3:4], s[10:11], s[8:9]"));
        let destination = "expected an aligned SGPR destination pair";
        assert_eq!(odd, (1, "s_or_b64".into(), destination));
    }

    #[test]
    fn lowers_the_64_bit_scalar_bitwise_operations() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let lowered = |line: &str| lower(&with(line)).unwrap().instructions.as_slice()[1].clone();
        let op = |mnemonic: &str| match lowered(&format!("{mnemonic} s[2:3], s[8:9], s[10:11]")) {
            ScalarOp64 { op, .. } => op,
            other => panic!("expected a 64-bit scalar operation, not {other:?}"),
        };

        assert_eq!(op("s_and_b64"), ir::ScalarOp64::AndB64);
        assert_eq!(op("s_xor_b64"), ir::ScalarOp64::XorB64);
        assert_eq!(op("s_or_not1_b64"), ir::ScalarOp64::OrN2B64);
        assert_eq!(op("s_nand_b64"), ir::ScalarOp64::NandB64);
        assert_eq!(op("s_nor_b64"), ir::ScalarOp64::NorB64);
        assert_eq!(op("s_xnor_b64"), ir::ScalarOp64::XnorB64);

        // A NOT is the XOR with 64 ones.
        let not = ScalarOp64 {
            op: ir::ScalarOp64::XorB64,
            dst: [Sgpr(2), Sgpr(3)],
            src0: ScalarSrc64::Sgprs([Sgpr(8), Sgpr(9)]),
            src1: ScalarSrc64::Const(u64::MAX),
        };
        assert_eq!(lowered("s_not_b64 s[2:3], s[8:9]"), not);

        // A literal with a clear sign bit extends alike by zeros or by its sign.
        let masked = ScalarOp64 {
            op: ir::ScalarOp64::AndB64,
            dst: [Sgpr(2), Sgpr(3)],
            src0: ScalarSrc64::Sgprs([Sgpr(8), Sgpr(9)]),
            src1: ScalarSrc64::Const(0xffff00),
        };
        assert_eq!(lowered("s_and_b64 s[2:3], s[8:9], 0xffff00"), masked);
    }

    #[test]
    fn lowers_the_64_bit_scalar_shifts() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let lowered = |line: &str| lower(&with(line)).unwrap().instructions.as_slice()[1].clone();
        let shift = |op, shift| ShiftScalar64 {
            op,
            dst: [Sgpr(2), Sgpr(3)],
            src: ScalarSrc64::Sgprs([Sgpr(8), Sgpr(9)]),
            shift,
        };

        // The count is one word: a register, not a pair.
        let by_register = shift(ir::ScalarShift64::LShlB64, ScalarSrc::Sgpr(Sgpr(6)));
        assert_eq!(lowered("s_lshl_b64 s[2:3], s[8:9], s6"), by_register);
        let by_constant = shift(ir::ScalarShift64::LShrB64, ScalarSrc::Const(36));
        assert_eq!(lowered("s_lshr_b64 s[2:3], s[8:9], 36"), by_constant);
        let arithmetic = shift(ir::ScalarShift64::AShrI64, ScalarSrc::Sgpr(Sgpr(6)));
        assert_eq!(lowered("s_ashr_i64 s[2:3], s[8:9], s6"), arithmetic);

        let pair = instruction_error(&with("s_lshl_b64 s[2:3], s[8:9], s[6:7]"));
        let count = "expected an SGPR or a 32-bit constant count or index";
        assert_eq!(pair, (1, "s_lshl_b64".into(), count));

        // A shifted literal and a literal count fit one encoding only when they are equal.
        let literals = instruction_error(&with("s_lshl_b64 s[2:3], 100, 200"));
        let reason = "expected at most one 32-bit literal";
        assert_eq!(literals, (1, "s_lshl_b64".into(), reason));
        assert!(lower(&with("s_lshl_b64 s[2:3], 100, 100")).is_ok());
    }

    #[test]
    fn lowers_the_64_bit_inequality_and_bit_comparisons() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let lowered = |line: &str| lower(&with(line)).unwrap().instructions.as_slice()[1].clone();
        let pair = ScalarSrc64::Sgprs([Sgpr(8), Sgpr(9)]);

        let differs = ScalarCmp64 {
            op: ir::ScalarCmp64Op::LgU64,
            src0: pair,
            src1: ScalarSrc64::Const(0),
        };
        assert_eq!(lowered("s_cmp_lg_u64 s[8:9], 0"), differs);

        // The index is one word; the mnemonic names the bit value that sets SCC.
        let clear = BitCmpScalar64 {
            src: pair,
            index: ScalarSrc::Sgpr(Sgpr(6)),
            expected: false,
        };
        assert_eq!(lowered("s_bitcmp0_b64 s[8:9], s6"), clear);
        let set = BitCmpScalar64 {
            src: pair,
            index: ScalarSrc::Const(63),
            expected: true,
        };
        assert_eq!(lowered("s_bitcmp1_b64 s[8:9], 63"), set);
    }

    #[test]
    fn lowers_a_conditional_branch_to_the_instruction_its_label_precedes() {
        let with = |lines: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", lines);
        let branch = |condition, target| CondBranch {
            condition,
            target: InstrId(target),
        };

        let back = lower(&with(
            ".Lback:\n\ts_cmp_lg_u32 s2, 0\n\ts_cbranch_scc1 .Lback",
        ))
        .unwrap();
        let taken_if_set = branch(BranchCondition::Scc1, 1);
        assert_eq!(back.instructions.as_slice()[2], taken_if_set);

        let ahead = lower(&with("s_cbranch_scc0 .Lahead\n.Lahead:")).unwrap();
        let taken_if_clear = branch(BranchCondition::Scc0, 2);
        assert_eq!(ahead.instructions.as_slice()[1], taken_if_clear);

        let on_vcc = lower(&with(
            ".Lback:\n\ts_cbranch_vccnz .Lback\n\ts_cbranch_vccz .Lback",
        ))
        .unwrap();
        let branches = [BranchCondition::VccNz, BranchCondition::VccZ].map(|vcc| branch(vcc, 1));
        assert_eq!(on_vcc.instructions.as_slice()[1..3], branches);

        let on_exec = lower(&with(
            ".Lback:\n\ts_cbranch_execz .Lback\n\ts_cbranch_execnz .Lback",
        ))
        .unwrap();
        let branches =
            [BranchCondition::ExecZ, BranchCondition::ExecNz].map(|exec| branch(exec, 1));
        assert_eq!(on_exec.instructions.as_slice()[1..3], branches);

        let undefined = instruction_error(&with("s_cbranch_scc0 .Lnowhere"));
        assert_eq!(undefined, (1, "s_cbranch_scc0".into(), "undefined label"));
        let register = instruction_error(&with("s_cbranch_scc0 s2"));
        assert_eq!(register, (1, "s_cbranch_scc0".into(), "expected a label"));
    }

    #[test]
    fn lowers_the_scalar_moves() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);
        let moved = |line: &str| lower(&with(line)).unwrap().instructions.as_slice()[1].clone();
        let to = |dst, src| MovScalar32 { dst, src };
        let from = |src| to(ScalarDst::Sgpr(Sgpr(6)), src);

        assert_eq!(moved("s_mov_b32 s6, s2"), from(ScalarSrc::Sgpr(Sgpr(2))));
        let literal = from(ScalarSrc::Const(0x20000));
        assert_eq!(moved("s_mov_b32 s6, 0x20000"), literal);

        // The assembly may print s_movk_i32's sign-extended 16 bits unsigned.
        assert_eq!(moved("s_movk_i32 s6, 0x100"), from(ScalarSrc::Const(0x100)));
        let negative = from(ScalarSrc::Const(0xffff_8000));
        assert_eq!(moved("s_movk_i32 s6, 0x8000"), negative);

        let wide = instruction_error(&with("s_movk_i32 s6, 0x10000"));
        assert_eq!(wide, (1, "s_movk_i32".into(), "expected a 16-bit integer"));

        // VCC's low half takes a word as its lane mask.
        let mask = to(ScalarDst::Vcc, ScalarSrc::Const(u32::MAX));
        assert_eq!(moved("s_mov_b32 vcc_lo, -1"), mask);
        let mask = to(ScalarDst::Vcc, ScalarSrc::Sgpr(Sgpr(2)));
        assert_eq!(moved("s_mov_b32 vcc_lo, s2"), mask);
        let to_vgpr = instruction_error(&with("s_mov_b32 v6, s2"));
        let destination = "expected an SGPR or vcc_lo destination";
        assert_eq!(to_vgpr, (1, "s_mov_b32".into(), destination));

        let pair = |src| MovScalar64 {
            dst: [Sgpr(6), Sgpr(7)],
            src,
        };
        let registers = pair(ScalarSrc64::Sgprs([Sgpr(8), Sgpr(9)]));
        assert_eq!(moved("s_mov_b64 s[6:7], s[8:9]"), registers);
        // A literal zero-extends to 64 bits.
        let literal = pair(ScalarSrc64::Const(0x7fff_ffff));
        assert_eq!(moved("s_mov_b64 s[6:7], 0x7fffffff"), literal);

        let odd = instruction_error(&with("s_mov_b64 s[7:8], s[8:9]"));
        let destination = "expected an aligned SGPR destination pair";
        assert_eq!(odd, (1, "s_mov_b64".into(), destination));
    }

    #[test]
    fn lowers_the_copy_of_a_first_lane_into_an_sgpr() {
        let with = |line: &str| COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", line);

        let kernel = lower(&with("v_readfirstlane_b32 s4, v1")).unwrap();
        let (dst, src) = (Sgpr(4), Vgpr(1));
        assert_eq!(
            kernel.instructions.as_slice()[1],
            ReadFirstLane { dst, src }
        );

        let to_vgpr = instruction_error(&with("v_readfirstlane_b32 v4, v1"));
        let destination = "expected one destination SGPR";
        assert_eq!(to_vgpr, (1, "v_readfirstlane_b32".into(), destination));

        let from_sgpr = instruction_error(&with("v_readfirstlane_b32 s4, s1"));
        let source = "expected one source VGPR";
        assert_eq!(from_sgpr, (1, "v_readfirstlane_b32".into(), source));

        let alone = instruction_error(&with("v_readfirstlane_b32 s4"));
        let count = "unsupported operand count";
        assert_eq!(alone, (1, "v_readfirstlane_b32".into(), count));
    }

    #[test]
    fn reads_ttmp7_and_ttmp9_and_writes_no_ttmp_register() {
        let shift = "v_lshlrev_b32_e32 v0, 2, v0";
        let with = |line: &str| COPY.replace(shift, line);

        let kernel = lower(&with(
            "v_dual_mov_b32 v1, ttmp9 :: v_dual_mov_b32 v2, ttmp7",
        ))
        .unwrap();
        let mov = |dst, src| DualHalf::Unary {
            op: ir::UnaryOp::Mov32,
            dst: Vgpr(dst),
            src: Vop3Src::Sgpr(src),
        };
        let halves = [mov(1, Sgpr::TTMP9), mov(2, Sgpr::TTMP7)];
        assert_eq!(kernel.instructions.as_slice()[1], Dual { halves });

        let source = "expected a VGPR, an SGPR or a 32-bit constant first source";
        let other = instruction_error(&with("v_mov_b32_e32 v1, ttmp8"));
        assert_eq!(other, (1, "v_mov_b32_e32".into(), source));

        let written = instruction_error(&with("s_load_b32 ttmp7, s[0:1], 0x0"));
        let destination = "expected one destination SGPR";
        assert_eq!(written, (1, "s_load_b32".into(), destination));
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
            instruction_error(&with("s_load_b128 s[0:3]", "s_load_b512 s[2:17]")),
            (
                0,
                "s_load_b512".into(),
                "expected an aligned sixteen-SGPR destination"
            )
        );
        assert_eq!(
            instruction_error(&with("v1, v0, s[0:1]", "v1, v0, s[0:1] offset:0x800000")),
            (
                3,
                "global_load_b32".into(),
                "expected a signed 24-bit byte offset"
            )
        );
        assert_eq!(
            instruction_error(&with("global_load_b32 v1, v0", "global_load_b32 v1")),
            (3, "global_load_b32".into(), "unsupported operand count")
        );
        assert_eq!(
            instruction_error(&with("global_store_b32 v0, v1", "global_store_b64 v0, v1")),
            (5, "global_store_b64".into(), "expected a VGPR source pair")
        );
        assert_eq!(
            instruction_error(&with(
                "global_store_b32 v0, v1",
                "global_store_b96 v0, v[1:2]"
            )),
            (5, "global_store_b96".into(), "expected a three-VGPR source")
        );
        assert_eq!(
            instruction_error(&with(
                "global_store_b32 v0, v1",
                "global_store_b128 v0, v[1:3]"
            )),
            (5, "global_store_b128".into(), "expected a four-VGPR source")
        );
    }
}
