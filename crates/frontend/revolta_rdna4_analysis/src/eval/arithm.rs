//! Vector ALU arithmetic: the value of a binary operation in one lane.

use revolta_expr::arithmetic::encoding::FloatFormat;
use revolta_expr::arithmetic::{compare, convert, exponent, select};
use revolta_expr::symbolic_full::{
    self, ExprArena, ExprId, ExprNode, IntegerRounding, Real, Type, Width,
};

use crate::ir::{
    BinOp, CmpOp, CmpPredicate, DualHalf, LaneMask, Signedness, TernaryOp, UnaryOp, Vgpr, Vop3Src,
};

use super::EvalError;
use super::wave::{WaveRegisters, as_f32, concrete_word};
use super::word_select::{is_word, select_words, word_select};

const F32: Type = Type::Float(Width(32));
const B32: Type = Type::Bits(Width(32));
const B64: Type = Type::Bits(Width(64));
const U32: Type = Type::Int(symbolic_full::Signedness::Unsigned, Width(32));
const I32: Type = Type::Int(symbolic_full::Signedness::Signed, Width(32));

enum OperandType {
    Word,
    F32,
}

fn operand_type(op: BinOp) -> OperandType {
    match op {
        BinOp::And32
        | BinOp::Or32
        | BinOp::Xor32
        | BinOp::LShlRev32
        | BinOp::LShrRev32
        | BinOp::AddU32
        | BinOp::SubU32
        | BinOp::SubRevU32
        | BinOp::AShrRevI32
        | BinOp::MinI32
        | BinOp::MaxI32
        | BinOp::MinU32
        | BinOp::MaxU32
        | BinOp::MulU32U24
        | BinOp::MulHiU32U24
        | BinOp::MulI32I24
        | BinOp::MulHiI32I24 => OperandType::Word,
        BinOp::AddF32
        | BinOp::SubF32
        | BinOp::SubRevF32
        | BinOp::MulF32
        | BinOp::MinF32
        | BinOp::MaxF32 => OperandType::F32,
    }
}

fn ternary_operand_type(op: TernaryOp) -> OperandType {
    if op.is_f32() {
        OperandType::F32
    } else {
        OperandType::Word
    }
}

/// `src0 op src1` in `lane`, each source read as `op`'s operand type.
pub(super) fn evaluate_bin_op(
    arena: &mut ExprArena,
    registers: &WaveRegisters,
    lane: usize,
    op: BinOp,
    src0: Vop3Src,
    src1: Vop3Src,
) -> Result<ExprId, EvalError> {
    let (a, b) = match operand_type(op) {
        OperandType::Word => (
            registers.read_src(arena, lane, src0)?,
            registers.read_src(arena, lane, src1)?,
        ),
        OperandType::F32 => (
            registers.read_f32_src(arena, lane, src0)?,
            registers.read_f32_src(arena, lane, src1)?,
        ),
    };

    // Integer operations need concrete words: a symbolic value is a float, without known bits.
    if matches!(operand_type(op), OperandType::Word) {
        concrete_words(arena, lane, [a, b])?;
    }
    Ok(match op {
        BinOp::And32 => arena.bit_and(B32, a, b),
        BinOp::Or32 => arena.bit_or(B32, a, b),
        BinOp::Xor32 => arena.bit_xor(B32, a, b),
        BinOp::LShlRev32 => shl32(arena, b, a),
        BinOp::LShrRev32 => lshr32(arena, b, a),
        BinOp::AddU32 => {
            let sum = arena.add(U32, a, b);
            low_word(arena, sum)
        }
        BinOp::SubU32 => {
            let difference = arena.sub(U32, a, b);
            low_word(arena, difference)
        }
        BinOp::SubRevU32 => {
            let difference = arena.sub(U32, b, a);
            low_word(arena, difference)
        }
        BinOp::AShrRevI32 => fold_concrete_words(arena, lane, [a, b], |[a, b]| {
            ((b as i32) >> (a & 31)) as u32
        })?,
        BinOp::MinI32 => fold_concrete_words(arena, lane, [a, b], |[a, b]| {
            (a as i32).min(b as i32) as u32
        })?,
        BinOp::MaxI32 => fold_concrete_words(arena, lane, [a, b], |[a, b]| {
            (a as i32).max(b as i32) as u32
        })?,
        BinOp::MinU32 => arena.min(U32, a, b),
        BinOp::MaxU32 => arena.max(U32, a, b),
        BinOp::MulU32U24 => {
            fold_concrete_words(arena, lane, [a, b], |[a, b]| mul_u24(a, b) as u32)?
        }
        BinOp::MulHiU32U24 => {
            fold_concrete_words(arena, lane, [a, b], |[a, b]| (mul_u24(a, b) >> 32) as u32)?
        }
        BinOp::MulI32I24 => {
            fold_concrete_words(arena, lane, [a, b], |[a, b]| mul_i24(a, b) as u32)?
        }
        BinOp::MulHiI32I24 => {
            fold_concrete_words(arena, lane, [a, b], |[a, b]| (mul_i24(a, b) >> 32) as u32)?
        }
        BinOp::AddF32 => arena.add(F32, a, b),
        BinOp::SubF32 => arena.sub(F32, a, b),
        BinOp::SubRevF32 => arena.sub(F32, b, a),
        BinOp::MulF32 => arena.mul(F32, a, b),
        BinOp::MinF32 => arena.min(F32, a, b),
        BinOp::MaxF32 => arena.max(F32, a, b),
    })
}

fn cmp_operand_type(op: CmpOp) -> OperandType {
    if op.is_f32() {
        OperandType::F32
    } else {
        OperandType::Word
    }
}

/// The boolean `src0 op src1` in `lane`, each source read as `op`'s operand type.
pub(super) fn evaluate_cmp(
    arena: &mut ExprArena,
    registers: &WaveRegisters,
    lane: usize,
    op: CmpOp,
    src0: Vop3Src,
    src1: Vgpr,
) -> Result<ExprId, EvalError> {
    let (a, b) = match cmp_operand_type(op) {
        OperandType::Word => (
            registers.read_src(arena, lane, src0)?,
            registers.read_vgpr(lane, src1)?,
        ),
        OperandType::F32 => (
            registers.read_f32_src(arena, lane, src0)?,
            registers.read_f32(arena, lane, src1)?,
        ),
    };
    compare(arena, lane, op, a, b)
}

/// `evaluate_cmp` over VOP3 sources.
pub(super) fn evaluate_cmp_e64(
    arena: &mut ExprArena,
    registers: &WaveRegisters,
    lane: usize,
    op: CmpOp,
    src0: Vop3Src,
    src1: Vop3Src,
) -> Result<ExprId, EvalError> {
    let (a, b) = match cmp_operand_type(op) {
        OperandType::Word => (
            registers.read_src(arena, lane, src0)?,
            registers.read_src(arena, lane, src1)?,
        ),
        OperandType::F32 => (
            registers.read_f32_src(arena, lane, src0)?,
            registers.read_f32_src(arena, lane, src1)?,
        ),
    };
    compare(arena, lane, op, a, b)
}

/// The boolean `src0 op src1` in `lane`, reading each source as two concrete words,
/// low word first, that together form one 64-bit integer of the given signedness.
pub(super) fn evaluate_cmp64(
    arena: &mut ExprArena,
    registers: &WaveRegisters,
    lane: usize,
    op: CmpPredicate,
    signedness: Signedness,
    src0: [Vop3Src; 2],
    src1: [Vop3Src; 2],
) -> Result<ExprId, EvalError> {
    let words = [
        registers.read_src(arena, lane, src0[0])?,
        registers.read_src(arena, lane, src0[1])?,
        registers.read_src(arena, lane, src1[0])?,
        registers.read_src(arena, lane, src1[1])?,
    ];
    let [a_low, a_high, b_low, b_high] = concrete_words(arena, lane, words)?;
    let a = (u64::from(a_high) << 32) | u64::from(a_low);
    let b = (u64::from(b_high) << 32) | u64::from(b_low);
    let order = match signedness {
        Signedness::Signed => (a as i64).cmp(&(b as i64)),
        Signedness::Unsigned => a.cmp(&b),
    };
    Ok(arena.bool_val(match op {
        CmpPredicate::Lt => order.is_lt(),
        CmpPredicate::Eq => order.is_eq(),
        CmpPredicate::Le => order.is_le(),
        CmpPredicate::Gt => order.is_gt(),
        CmpPredicate::Ne => order.is_ne(),
        CmpPredicate::Ge => order.is_ge(),
    }))
}

/// The bitwise (in)equality of two f32 words of which one is symbolic, the shared bit equality
/// of floats over each word read as an f32 (a word select as the select of its words' floats).
fn compare_real_words(arena: &mut ExprArena, equal: bool, a: ExprId, b: ExprId) -> Option<ExprId> {
    if concrete_word(arena, a).is_some() && concrete_word(arena, b).is_some() {
        return None;
    }
    let a = as_f32(arena, a)?;
    let b = as_f32(arena, b)?;
    compare::bits_equality(arena, FloatFormat::F32, equal, a, b)
        .ok()
        .flatten()
}

/// An integer comparison needs concrete words, which it reinterprets as `op`'s signedness.
fn compare(
    arena: &mut ExprArena,
    lane: usize,
    op: CmpOp,
    a: ExprId,
    b: ExprId,
) -> Result<ExprId, EvalError> {
    if matches!(op, CmpOp::EqU32 | CmpOp::NeU32)
        && let Some(predicate) = compare_real_words(arena, op == CmpOp::EqU32, a, b)
    {
        return Ok(predicate);
    }
    let words = |arena: &ExprArena| match (concrete_word(arena, a), concrete_word(arena, b)) {
        (Some(a), Some(b)) => Ok((a, b)),
        _ => Err(EvalError::SymbolicWord { lane }),
    };
    let unsigned = |arena: &ExprArena| words(arena).map(|(a, b)| a.cmp(&b));

    Ok(match op {
        CmpOp::EqU32 => arena.bool_val(unsigned(arena)?.is_eq()),
        CmpOp::NeU32 => arena.bool_val(unsigned(arena)?.is_ne()),
        CmpOp::LtF32 => arena.lt(F32, a, b),
        CmpOp::LeF32 => arena.le(F32, a, b),
        CmpOp::GtF32 => arena.gt(F32, a, b),
        CmpOp::GeF32 => arena.ge(F32, a, b),
        CmpOp::EqF32 => arena.eq(F32, a, b),
        CmpOp::LgF32 => arena.ne(F32, a, b),
    })
}

/// `src0 * 2^src1` in `lane`, for a concrete i32 exponent.
pub(super) fn evaluate_ldexp_f32(
    arena: &mut ExprArena,
    registers: &WaveRegisters,
    lane: usize,
    src0: Vop3Src,
    src1: Vop3Src,
) -> Result<ExprId, EvalError> {
    let value = registers.read_f32_src(arena, lane, src0)?;
    let exponent = registers.read_src(arena, lane, src1)?;
    if let Some(exponent) = concrete_word(arena, exponent) {
        return Ok(exponent::scale_by_power_of_two(
            arena,
            F32,
            value,
            exponent as i32,
        ));
    }
    if exponent::is_symbolic_exponent(arena, exponent) {
        if let Some(exponential) = exponent::accurate_exp(arena, F32, value, exponent) {
            return Ok(exponential);
        }
        return Ok(exponent::scale_by_exponent(arena, F32, value, exponent));
    }
    let (condition, then, otherwise) =
        word_select(arena, exponent).ok_or(EvalError::SymbolicWord { lane })?;
    let (Some(then), Some(otherwise)) =
        (concrete_word(arena, then), concrete_word(arena, otherwise))
    else {
        // OCML's `expm1` clamps its `rndne` exponent, `n == 128 ? 127 : n`: each side scales.
        let mut scale = |exponent: ExprId| match concrete_word(arena, exponent) {
            Some(word) => Ok(exponent::scale_by_power_of_two(
                arena,
                F32,
                value,
                word as i32,
            )),
            None if exponent::is_symbolic_exponent(arena, exponent) => {
                Ok(exponent::scale_by_exponent(arena, F32, value, exponent))
            }
            None => Err(EvalError::SymbolicWord { lane }),
        };
        let (then, otherwise) = (scale(then)?, scale(otherwise)?);
        return Ok(arena.select(F32, condition, then, otherwise));
    };
    let exponents = [then as i32, otherwise as i32];
    if let Some(unshifted) = exponent::denormal_exp2_shift(arena, F32, value, condition, exponents)
    {
        return Ok(unshifted);
    }
    let then = exponent::scale_by_power_of_two(arena, F32, value, exponents[0]);
    let otherwise = exponent::scale_by_power_of_two(arena, F32, value, exponents[1]);
    Ok(arena.select(F32, condition, then, otherwise))
}

/// `VCC ? src1 : src0` in `lane`. A word selected against a real is the f32 its bits encode,
/// read as `WaveRegisters::read_f32` reads it; two words are selected by `select_words`.
pub(super) fn evaluate_cndmask(
    arena: &mut ExprArena,
    registers: &WaveRegisters,
    lane: usize,
    src0: Vop3Src,
    src1: Vgpr,
) -> Result<ExprId, EvalError> {
    let condition = registers.read_vcc(lane)?;
    let a = registers.read_src(arena, lane, src0)?;
    let b = registers.read_vgpr(lane, src1)?;
    if let Some(word) = select::equal_arms(arena, condition, b, a) {
        return Ok(word);
    }
    if let Some(word) = select_words(arena, condition, a, b) {
        return Ok(word);
    }
    if let Some(exponent) = exponent::select(arena, condition, b, a) {
        return Ok(exponent);
    }
    let (a, b) = match (is_word(arena, a), is_word(arena, b)) {
        (true, false) => (registers.read_f32_src(arena, lane, src0)?, b),
        (false, true) => (a, registers.read_f32(arena, lane, src1)?),
        _ => (a, b),
    };
    if let Some(value) = select::real_arms(arena, F32, condition, b, a) {
        return Ok(value);
    }
    Ok(arena.select(B32, condition, b, a))
}

/// `mask ? src1 : src0` in `lane`, each source mixed with the other as `evaluate_cndmask` does.
pub(super) fn evaluate_cndmask_e64(
    arena: &mut ExprArena,
    registers: &WaveRegisters,
    lane: usize,
    src0: Vop3Src,
    src1: Vop3Src,
    mask: LaneMask,
) -> Result<ExprId, EvalError> {
    let condition = registers.read_lane_condition(arena, lane, mask)?;
    let a = registers.read_src(arena, lane, src0)?;
    let b = registers.read_src(arena, lane, src1)?;
    if let Some(word) = select::equal_arms(arena, condition, b, a) {
        return Ok(word);
    }
    if let Some(word) = select_words(arena, condition, a, b) {
        return Ok(word);
    }
    if let Some(exponent) = exponent::select(arena, condition, b, a) {
        return Ok(exponent);
    }
    // A symbolic source is a real, so a concrete word selected against it must be the f32 its
    // bits encode, or the select would mix raw bits with reals.
    let (a, b) = match (is_word(arena, a), is_word(arena, b)) {
        (true, false) => (registers.read_f32_src(arena, lane, src0)?, b),
        (false, true) => (a, registers.read_f32_src(arena, lane, src1)?),
        _ => (a, b),
    };
    if let Some(value) = select::real_arms(arena, F32, condition, b, a) {
        return Ok(value);
    }
    Ok(arena.select(B32, condition, b, a))
}

/// `src0 * src1 + dst` in `lane`, each read as an f32.
pub(super) fn evaluate_fmac(
    arena: &mut ExprArena,
    registers: &WaveRegisters,
    lane: usize,
    dst: Vgpr,
    src0: Vop3Src,
    src1: Vgpr,
) -> Result<ExprId, EvalError> {
    let a = registers.read_f32_src(arena, lane, src0)?;
    let b = registers.read_f32(arena, lane, src1)?;
    let c = registers.read_f32(arena, lane, dst)?;
    Ok(arena.fma(F32, a, b, c))
}

/// `op src` in `lane`, the source read as `op`'s operand type.
pub(super) fn evaluate_unary_op(
    arena: &mut ExprArena,
    registers: &WaveRegisters,
    lane: usize,
    op: UnaryOp,
    src: Vop3Src,
) -> Result<ExprId, EvalError> {
    let a = match unary_operand_type(op) {
        OperandType::Word => registers.read_src(arena, lane, src)?,
        OperandType::F32 => registers.read_f32_src(arena, lane, src)?,
    };

    let non_symbolic_word =
        |arena: &ExprArena| concrete_word(arena, a).ok_or(EvalError::SymbolicWord { lane });

    Ok(match op {
        UnaryOp::Mov32 => a,
        UnaryOp::Not32 => {
            non_symbolic_word(arena)?;
            not32(arena, a)
        }
        UnaryOp::CvtF32I32 => {
            let value = Real::from_i64(i64::from(non_symbolic_word(arena)? as i32));
            arena.real(value)
        }
        UnaryOp::CvtF32U32 => {
            let value = Real::from_i64(i64::from(non_symbolic_word(arena)?));
            arena.real(value)
        }
        UnaryOp::CvtI32F32 => match (truncate_to_i32(arena, a), arena.value_node(a)) {
            (Some(truncated), _) => arena.int(i64::from(truncated as u32)),
            // A rounded real is an integer already: kept as a symbolic i32 for `v_ldexp_f32`.
            (None, &ExprNode::RoundEven(x)) => arena.round_even(I32, x),
            (None, _) => return Err(EvalError::SymbolicWord { lane }),
        },
        UnaryOp::CvtU32F32 => {
            let truncated = truncate_to_u32(arena, a).ok_or(EvalError::SymbolicWord { lane })?;
            arena.int(i64::from(truncated))
        }
        UnaryOp::Exp2F32 => arena.exp2(F32, a),
        UnaryOp::RcpF32 => arena.rcp(F32, a),
    })
}

fn unary_operand_type(op: UnaryOp) -> OperandType {
    match op {
        UnaryOp::Mov32 | UnaryOp::Not32 | UnaryOp::CvtF32I32 | UnaryOp::CvtF32U32 => {
            OperandType::Word
        }
        UnaryOp::CvtI32F32 | UnaryOp::CvtU32F32 | UnaryOp::Exp2F32 | UnaryOp::RcpF32 => {
            OperandType::F32
        }
    }
}

/// The destination and the value of one half of a dual instruction in `lane`.
pub(super) fn evaluate_dual_half(
    arena: &mut ExprArena,
    registers: &WaveRegisters,
    lane: usize,
    half: DualHalf,
) -> Result<(Vgpr, ExprId), EvalError> {
    let value = match half {
        DualHalf::Unary { op, src, .. } => evaluate_unary_op(arena, registers, lane, op, src)?,
        DualHalf::Bin { op, src0, src1, .. } => {
            evaluate_bin_op(arena, registers, lane, op, src0, src1)?
        }
        DualHalf::FmacF32 { dst, src0, src1 } => {
            evaluate_fmac(arena, registers, lane, dst, src0, src1)?
        }
    };
    Ok((half.dst(), value))
}

/// `op(srcs)` in `lane`, each source read as `op`'s operand type.
pub(super) fn evaluate_ternary_op(
    arena: &mut ExprArena,
    registers: &WaveRegisters,
    lane: usize,
    op: TernaryOp,
    srcs: [Vop3Src; 3],
) -> Result<ExprId, EvalError> {
    let [a, b, c] = srcs.map(|src| match ternary_operand_type(op) {
        OperandType::Word => registers.read_src(arena, lane, src),
        OperandType::F32 => registers.read_f32_src(arena, lane, src),
    });
    let (a, b, c) = (a?, b?, c?);

    // Integer operations need concrete words: a symbolic value is a float, without known bits.
    if matches!(ternary_operand_type(op), OperandType::Word) {
        concrete_words(arena, lane, [a, b, c])?;
    }
    let min_max = if op.is_f32() { F32 } else { U32 };
    Ok(match op {
        TernaryOp::AddLShl32 => {
            let sum = arena.add(U32, a, b);
            let sum = low_word(arena, sum);
            shl32(arena, sum, c)
        }
        TernaryOp::Bfe32 => {
            let shifted = lshr32(arena, a, b);
            let width = low_five_bits(arena, c);
            let one = arena.int(1);
            let bit = arena.shl(B32, one, width);
            let mask = arena.sub(U32, bit, one);
            arena.bit_and(B32, shifted, mask)
        }
        TernaryOp::LShlOr32 => {
            let shifted = shl32(arena, a, b);
            arena.bit_or(B32, shifted, c)
        }
        TernaryOp::Or3_32 => {
            let ab = arena.bit_or(B32, a, b);
            arena.bit_or(B32, ab, c)
        }
        TernaryOp::LShlAdd32 => {
            let shifted = shl32(arena, a, b);
            let sum = arena.add(U32, shifted, c);
            low_word(arena, sum)
        }
        TernaryOp::Add3_32 => {
            let ab = arena.add(U32, a, b);
            let sum = arena.add(U32, ab, c);
            low_word(arena, sum)
        }
        TernaryOp::AndOr32 => {
            let masked = arena.bit_and(B32, a, b);
            arena.bit_or(B32, masked, c)
        }
        TernaryOp::Xad32 => {
            let xor = arena.bit_xor(B32, a, b);
            let sum = arena.add(U32, xor, c);
            low_word(arena, sum)
        }
        TernaryOp::Bfi32 => {
            let inserted = arena.bit_and(B32, a, b);
            let not_a = not32(arena, a);
            let kept = arena.bit_and(B32, not_a, c);
            arena.bit_or(B32, inserted, kept)
        }
        TernaryOp::BfeI32 => {
            fold_concrete_words(arena, lane, [a, b, c], |[a, b, c]| bfe_i32(a, b, c))?
        }
        TernaryOp::AlignBit32 => {
            let amount = low_five_bits(arena, c);
            align(arena, a, b, amount)
        }
        TernaryOp::AlignByte32 => {
            let three = arena.int(3);
            let bytes = arena.bit_and(B32, c, three);
            let eight = arena.int(8);
            let amount = arena.mul(U32, bytes, eight);
            align(arena, a, b, amount)
        }
        TernaryOp::MadU32U24 => fold_concrete_words(arena, lane, [a, b, c], |[a, b, c]| {
            (mul_u24(a, b) as u32).wrapping_add(c)
        })?,
        TernaryOp::MadI32I24 => fold_concrete_words(arena, lane, [a, b, c], |[a, b, c]| {
            (mul_i24(a, b) as u32).wrapping_add(c)
        })?,
        TernaryOp::Min3I32 => fold_concrete_words(arena, lane, [a, b, c], |[a, b, c]| {
            (a as i32).min(b as i32).min(c as i32) as u32
        })?,
        TernaryOp::Max3I32 => fold_concrete_words(arena, lane, [a, b, c], |[a, b, c]| {
            (a as i32).max(b as i32).max(c as i32) as u32
        })?,
        TernaryOp::Med3I32 => fold_concrete_words(arena, lane, [a, b, c], |[a, b, c]| {
            let [a, b, c] = [a, b, c].map(|word| word as i32);
            a.min(b).max(a.max(b).min(c)) as u32
        })?,
        TernaryOp::Min3U32 | TernaryOp::Min3F32 => {
            let ab = arena.min(min_max, a, b);
            arena.min(min_max, ab, c)
        }
        TernaryOp::Max3U32 | TernaryOp::Max3F32 => {
            let ab = arena.max(min_max, a, b);
            arena.max(min_max, ab, c)
        }
        TernaryOp::Med3U32 | TernaryOp::Med3F32 => arena.median3(min_max, a, b, c),
    })
}

/// Read concrete words, rejecting operands whose bit patterns are unknown.
fn concrete_words<const N: usize>(
    arena: &ExprArena,
    lane: usize,
    values: [ExprId; N],
) -> Result<[u32; N], EvalError> {
    let mut words = [0; N];
    for (word, value) in words.iter_mut().zip(values) {
        *word = concrete_word(arena, value).ok_or(EvalError::SymbolicWord { lane })?;
    }
    Ok(words)
}

/// Evaluate `op` on concrete words and store the result in the expression arena.
fn fold_concrete_words<const N: usize>(
    arena: &mut ExprArena,
    lane: usize,
    values: [ExprId; N],
    op: impl FnOnce([u32; N]) -> u32,
) -> Result<ExprId, EvalError> {
    let words = concrete_words(arena, lane, values)?;
    Ok(arena.int(i64::from(op(words))))
}

fn mul_u24(a: u32, b: u32) -> u64 {
    u64::from(a & 0xff_ffff) * u64::from(b & 0xff_ffff)
}

fn mul_i24(a: u32, b: u32) -> i64 {
    let sext24 = |word: u32| ((word << 8) as i32) >> 8;
    i64::from(sext24(a)) * i64::from(sext24(b))
}

/// The `width`-bit field of `value` at bit `offset`, sign-extended, as LLVM 21.1.8's
/// `constantFoldBFE` computes it: a field past bit 31 is the arithmetic shift.
fn bfe_i32(value: u32, offset: u32, width: u32) -> u32 {
    let (offset, width) = (offset & 31, width & 31);
    if width == 0 {
        0
    } else if offset + width < 32 {
        (((value << (32 - offset - width)) as i32) >> (32 - width)) as u32
    } else {
        ((value as i32) >> offset) as u32
    }
}

/// The low word of the 64-bit `high:low` shifted right by `amount`, which is below 32.
fn align(arena: &mut ExprArena, high: ExprId, low: ExprId, amount: ExprId) -> ExprId {
    let thirty_two = arena.int(32);
    let upper = arena.shl(B64, high, thirty_two);
    let joined = arena.bit_or(B64, upper, low);
    let shifted = arena.lshr(B64, joined, amount);
    let mask = arena.int(i64::from(u32::MAX));
    arena.bit_and(B64, shifted, mask)
}

/// The word's 32 bits inverted.
fn not32(arena: &mut ExprArena, value: ExprId) -> ExprId {
    let mask = arena.int(i64::from(u32::MAX));
    arena.bit_xor(B32, value, mask)
}

/// A concrete real truncated toward zero and clamped to the u32 range; `None` when symbolic.
fn truncate_to_u32(arena: &ExprArena, value: ExprId) -> Option<u32> {
    convert::to_integer(arena, value, IntegerRounding::TowardZero, U32)
        .map(|n| u32::try_from(n).expect("saturated to the u32 range"))
}

/// A concrete real truncated toward zero and clamped to the i32 range; `None` when symbolic.
fn truncate_to_i32(arena: &ExprArena, value: ExprId) -> Option<i32> {
    convert::to_integer(arena, value, IntegerRounding::TowardZero, I32)
        .map(|n| i32::try_from(n).expect("saturated to the i32 range"))
}

/// The low 32 bits of a concrete integer result.
fn low_word(arena: &mut ExprArena, value: ExprId) -> ExprId {
    let mask = arena.int(i64::from(u32::MAX));
    arena.bit_and(B32, value, mask)
}

/// `count & 31`: AMD uses only the low five bits of a shift count, so 34 becomes 2 and 32
/// becomes 0.
fn low_five_bits(arena: &mut ExprArena, count: ExprId) -> ExprId {
    let mask = arena.int(31);
    arena.bit_and(B32, count, mask)
}

/// `value << (shift & 31)`, keeping the low 32 bits.
fn shl32(arena: &mut ExprArena, value: ExprId, shift: ExprId) -> ExprId {
    let amount = low_five_bits(arena, shift);
    let shifted = arena.shl(B32, value, amount);
    low_word(arena, shifted)
}

/// The logical `value >> (shift & 31)`.
fn lshr32(arena: &mut ExprArena, value: ExprId, shift: ExprId) -> ExprId {
    let amount = low_five_bits(arena, shift);
    arena.lshr(B32, value, amount)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::Sgpr;

    /// `value << count` in one lane, with the count as a constant.
    fn shift(arena: &mut ExprArena, value: ExprId, count: u32) -> Result<ExprId, EvalError> {
        let mut registers = WaveRegisters::default();
        registers.write_vgpr(3, Vgpr(1), value).unwrap();
        let (count, value) = (Vop3Src::Inline(count), Vop3Src::Vgpr(Vgpr(1)));
        evaluate_bin_op(arena, &registers, 3, BinOp::LShlRev32, count, value)
    }

    #[test]
    fn shifts_by_the_low_five_bits_and_keeps_the_low_word() {
        let mut arena = ExprArena::new();
        let mut shifted = |value: u32, count| {
            let value = arena.int(i64::from(value));
            let result = shift(&mut arena, value, count).unwrap();
            arena.as_int_const(result)
        };

        assert_eq!(shifted(5, 2), Some(20));
        assert_eq!(shifted(5, 34), Some(20));
        assert_eq!(shifted(5, 32), Some(5));
        assert_eq!(shifted(0xffff_ffff, 4), Some(0xffff_fff0));
    }

    /// `a op b` in one lane, as printed.
    fn float_op(
        arena: &mut ExprArena,
        op: BinOp,
        a: ExprId,
        b: ExprId,
    ) -> Result<String, EvalError> {
        let mut registers = WaveRegisters::default();
        registers.write_vgpr(3, Vgpr(1), a).unwrap();
        registers.write_vgpr(3, Vgpr(2), b).unwrap();

        let (a, b) = (Vop3Src::Vgpr(Vgpr(1)), Vop3Src::Vgpr(Vgpr(2)));
        let result = evaluate_bin_op(arena, &registers, 3, op, a, b)?;
        Ok(arena.display_expr(result))
    }

    fn sum(arena: &mut ExprArena, a: ExprId, b: ExprId) -> Result<String, EvalError> {
        float_op(arena, BinOp::AddF32, a, b)
    }

    #[test]
    fn compares_floats_as_reals() {
        let mut arena = ExprArena::new();
        let name = arena.intern_string("a");
        let x = arena.input_element(name, 0);
        let two = arena.int(0x4000_0000);
        let mut registers = WaveRegisters::default();
        registers.write_vgpr(3, Vgpr(1), x).unwrap();
        registers.write_vgpr(3, Vgpr(2), two).unwrap();

        let mut compared = |op, src0, src1| {
            let predicate = evaluate_cmp(&mut arena, &registers, 3, op, src0, src1);
            arena.display_expr(predicate.unwrap())
        };
        let mut greater = |src0, src1| compared(CmpOp::GtF32, src0, src1);
        // -126 is 0xc2fc0000 as an f32.
        assert_eq!(
            greater(Vop3Src::Inline(0xc2fc_0000), Vgpr(1)),
            "(-126 > a[0])"
        );
        assert_eq!(greater(Vop3Src::Vgpr(Vgpr(1)), Vgpr(2)), "(a[0] > 2)");
        assert_eq!(greater(Vop3Src::Inline(0x4080_0000), Vgpr(2)), "(4 > 2)");

        let less = compared(CmpOp::LtF32, Vop3Src::Vgpr(Vgpr(2)), Vgpr(1));
        assert_eq!(less, "(2 < a[0])");
        let at_most = compared(CmpOp::LeF32, Vop3Src::Inline(0), Vgpr(1));
        assert_eq!(at_most, "(0 <= a[0])");
        let at_least = compared(CmpOp::GeF32, Vop3Src::Vgpr(Vgpr(1)), Vgpr(2));
        assert_eq!(at_least, "(a[0] >= 2)");
        let equal = compared(CmpOp::EqF32, Vop3Src::Vgpr(Vgpr(1)), Vgpr(2));
        assert_eq!(equal, "(a[0] == 2)");
        let differ = compared(CmpOp::LgF32, Vop3Src::Vgpr(Vgpr(1)), Vgpr(2));
        assert_eq!(differ, "(a[0] != 2)");
    }

    #[test]
    fn selects_words_and_reals_by_the_vcc_bit() {
        let mut arena = ExprArena::new();
        let name = arena.intern_string("a");
        let [x, y] = [0, 1].map(|index| arena.input_element(name, index));
        let mut registers = WaveRegisters::default();
        registers.write_vgpr(3, Vgpr(1), x).unwrap();
        registers.write_vgpr(3, Vgpr(2), y).unwrap();

        let below = Vop3Src::Inline(0xc2fc_0000);
        let condition = evaluate_cmp(&mut arena, &registers, 3, CmpOp::GtF32, below, Vgpr(1));
        registers.write_vcc(3, condition.unwrap());
        let [zero, sixty_four] = [0, 0x4280_0000].map(Vop3Src::Inline);
        let [x, y] = [1, 2].map(|reg| Vop3Src::Vgpr(Vgpr(reg)));

        let mut selected = |src0, src1| {
            let value = evaluate_cndmask_e64(&mut arena, &registers, 3, src0, src1, LaneMask::Vcc);
            arena.display_expr(value.unwrap())
        };
        // Two words keep their bits; a word beside a real is the f32 it encodes.
        let words = "((-126 > a[0]) ? 1115684864 : 0)";
        assert_eq!(selected(zero, sixty_four), words);
        assert_eq!(selected(zero, zero), "0");
        assert_eq!(selected(y, sixty_four), "((-126 > a[0]) ? 64 : a[1])");
        assert_eq!(selected(x, y), "((-126 > a[0]) ? a[1] : a[0])");

        // A float operation reads the selected words as the floats they encode.
        let word = evaluate_cndmask_e64(&mut arena, &registers, 3, zero, sixty_four, LaneMask::Vcc)
            .unwrap();
        registers.write_vgpr(3, Vgpr(4), word).unwrap();
        let shifted = Vop3Src::Vgpr(Vgpr(4));
        let sum = evaluate_bin_op(&mut arena, &registers, 3, BinOp::AddF32, x, shifted).unwrap();
        assert_eq!(arena.display_expr(sum), "(a[0] + ((-126 > a[0]) ? 64 : 0))");

        // Lane 4's VCC bit was never written.
        let unwritten =
            evaluate_cndmask_e64(&mut arena, &registers, 4, zero, sixty_four, LaneMask::Vcc);
        assert_eq!(unwritten, Err(EvalError::UninitializedVcc { lane: 4 }));
    }

    #[test]
    fn selects_its_second_source_where_the_vcc_bit_is_set() {
        let mut arena = ExprArena::new();
        let name = arena.intern_string("a");
        let [x, y] = [0, 1].map(|index| arena.input_element(name, index));
        let mut registers = WaveRegisters::default();
        registers.write_vgpr(3, Vgpr(1), x).unwrap();
        registers.write_vgpr(3, Vgpr(2), y).unwrap();

        let above = Vop3Src::Inline(0x42ae_ac50);
        let condition = evaluate_cmp(&mut arena, &registers, 3, CmpOp::LtF32, above, Vgpr(1));
        registers.write_vcc(3, condition.unwrap());
        let mut selected = |src0, src1| {
            let value = evaluate_cndmask(&mut arena, &registers, 3, src0, src1);
            arena.display_expr(value.unwrap())
        };

        // A constant beside a real is the f32 it encodes.
        let reals = selected(Vop3Src::Vgpr(Vgpr(1)), Vgpr(2));
        assert_eq!(reals, "((87.3365478515625 < a[0]) ? a[1] : a[0])");
        let one = selected(Vop3Src::Inline(0x3f80_0000), Vgpr(2));
        assert_eq!(one, "((87.3365478515625 < a[0]) ? a[1] : 1)");

        // Lane 4's VCC bit was never written.
        let unwritten = evaluate_cndmask(&mut arena, &registers, 4, above, Vgpr(2));
        assert_eq!(unwritten, Err(EvalError::UninitializedVcc { lane: 4 }));
    }

    #[test]
    fn selects_by_the_lanes_bit_of_a_mask_word_in_an_sgpr() {
        let mut arena = ExprArena::new();
        let name = arena.intern_string("a");
        let x = arena.input_element(name, 0);
        let mut registers = WaveRegisters::default();
        registers.write_vgpr(3, Vgpr(1), x).unwrap();
        let [set, clear] = [0b1000, 0b0111].map(|word| arena.int(word));
        registers.write_sgpr(Sgpr(2), set).unwrap();
        registers.write_sgpr(Sgpr(3), clear).unwrap();
        registers.write_sgpr(Sgpr(4), x).unwrap();

        let mut selected = |mask| {
            let (first, second) = (Vop3Src::Vgpr(Vgpr(1)), Vop3Src::Inline(0x4000_0000));
            let mask = LaneMask::Sgpr(Sgpr(mask));
            let value = evaluate_cndmask_e64(&mut arena, &registers, 3, first, second, mask);
            value.map(|value| arena.display_expr(value))
        };
        // Lane 3 reads bit 3 of the word.
        assert_eq!(selected(2).unwrap(), "(true ? 2 : a[0])");
        assert_eq!(selected(3).unwrap(), "(false ? 2 : a[0])");

        // A mask must hold known bits.
        assert_eq!(selected(4), Err(EvalError::SymbolicSgpr(Sgpr(4))));
        assert_eq!(selected(5), Err(EvalError::UninitializedSgpr(Sgpr(5))));
    }

    #[test]
    fn scales_by_a_power_of_two() {
        let mut arena = ExprArena::new();
        let name = arena.intern_string("a");
        let [x, y] = [0, 1].map(|index| arena.input_element(name, index));
        let mut registers = WaveRegisters::default();
        registers.write_vgpr(3, Vgpr(1), x).unwrap();
        registers.write_vgpr(3, Vgpr(2), y).unwrap();
        let [x, y] = [1, 2].map(|reg| Vop3Src::Vgpr(Vgpr(reg)));

        let mut scaled = |registers: &WaveRegisters, value, exponent| {
            let result = evaluate_ldexp_f32(&mut arena, registers, 3, value, exponent);
            result.map(|value| arena.display_expr(value))
        };
        assert_eq!(
            scaled(&registers, x, Vop3Src::Inline(3)).unwrap(),
            "(a[0] * 8)"
        );
        // The exponent is a signed word: 0xfffffffe is -2.
        let quarter = scaled(&registers, x, Vop3Src::Inline(0xffff_fffe));
        assert_eq!(quarter.unwrap(), "(a[0] * 0.25)");
        // A symbolic exponent has no known bits.
        let symbolic = Err(EvalError::SymbolicWord { lane: 3 });
        assert_eq!(scaled(&registers, x, y), symbolic);
    }

    #[test]
    fn reads_the_denormal_guard_of_exp2_as_the_exp2_it_guards() {
        let mut arena = ExprArena::new();
        let name = arena.intern_string("a");
        let x = arena.input_element(name, 0);
        let mut registers = WaveRegisters::default();
        registers.write_vgpr(3, Vgpr(1), x).unwrap();
        let reg = |reg| Vop3Src::Vgpr(Vgpr(reg));

        // LLVM's exp2: below -126 the input is raised by 64 and the result scaled by 2^-64.
        let below = Vop3Src::Inline(0xc2fc_0000);
        let condition = evaluate_cmp(&mut arena, &registers, 3, CmpOp::GtF32, below, Vgpr(1));
        registers.write_vcc(3, condition.unwrap());
        let [zero, raise, lower] = [0, 0x4280_0000, 0xffff_ffc0].map(Vop3Src::Inline);
        let shift =
            evaluate_cndmask_e64(&mut arena, &registers, 3, zero, raise, LaneMask::Vcc).unwrap();
        registers.write_vgpr(3, Vgpr(2), shift).unwrap();
        let sum = evaluate_bin_op(&mut arena, &registers, 3, BinOp::AddF32, reg(1), reg(2));
        registers.write_vgpr(3, Vgpr(3), sum.unwrap()).unwrap();
        let power = evaluate_unary_op(&mut arena, &registers, 3, UnaryOp::Exp2F32, reg(3));
        registers.write_vgpr(3, Vgpr(4), power.unwrap()).unwrap();
        let exponent =
            evaluate_cndmask_e64(&mut arena, &registers, 3, zero, lower, LaneMask::Vcc).unwrap();
        registers.write_vgpr(3, Vgpr(5), exponent).unwrap();

        let guarded = evaluate_ldexp_f32(&mut arena, &registers, 3, reg(4), reg(5)).unwrap();
        assert_eq!(arena.display_expr(guarded), "exp2(a[0])");

        // Another value under the same exponents is scaled on each side of the select.
        let scaled = evaluate_ldexp_f32(&mut arena, &registers, 3, reg(1), reg(5)).unwrap();
        let sides = "((-126 > a[0]) ? (a[0] * 0.00000000000000000005421010862427522) : (a[0] * 1))";
        assert_eq!(arena.display_expr(scaled), sides);
    }

    #[test]
    fn compares_words_by_their_bits() {
        let mut arena = ExprArena::new();
        let name = arena.intern_string("a");
        let [x, y] = [0, 1].map(|index| arena.input_element(name, index));
        let seven = arena.int(7);
        let mut registers = WaveRegisters::default();
        registers.write_vgpr(3, Vgpr(1), x).unwrap();
        registers.write_vgpr(3, Vgpr(2), y).unwrap();
        registers.write_vgpr(3, Vgpr(3), seven).unwrap();
        let [x, y, seven] = [1, 2, 3].map(|reg| Vop3Src::Vgpr(Vgpr(reg)));

        let mut compared = |op, src0, src1| {
            let predicate = evaluate_cmp_e64(&mut arena, &registers, 3, op, src0, src1);
            predicate.map(|predicate| arena.display_expr(predicate))
        };
        // Two concrete words compare bitwise.
        assert_eq!(
            compared(CmpOp::EqU32, seven, Vop3Src::Inline(7)).unwrap(),
            "true"
        );
        assert_eq!(
            compared(CmpOp::NeU32, seven, Vop3Src::Inline(7)).unwrap(),
            "false"
        );

        // A symbolic word is a real: its bits equal another float's exactly when the reals do.
        assert_eq!(compared(CmpOp::EqU32, x, y).unwrap(), "(a[0] == a[1])");
        assert_eq!(compared(CmpOp::NeU32, x, y).unwrap(), "(a[0] != a[1])");
        assert_eq!(compared(CmpOp::EqU32, x, x).unwrap(), "true");
        let zero = compared(CmpOp::EqU32, x, Vop3Src::Inline(0));
        assert_eq!(zero.unwrap(), "(a[0] == 0)");

        // No real has a NaN's bits.
        let nan = compared(CmpOp::EqU32, x, Vop3Src::Inline(0x7fc0_0000));
        assert_eq!(nan, Err(EvalError::SymbolicWord { lane: 3 }));
    }

    #[test]
    fn compares_64_bit_integers_as_two_words_low_first() {
        let mut arena = ExprArena::new();
        let mut registers = WaveRegisters::default();
        // a = 0xffff_ffff_0000_0005 in v[1:2] and b = 0x0000_0001_0000_0000 in s[4:5]: a is
        // below b as signed and above it as unsigned.
        for (reg, word) in [(1, 5), (2, 0xffff_ffff)] {
            let word = arena.int(word);
            registers.write_vgpr(3, Vgpr(reg), word).unwrap();
        }
        for (reg, word) in [(4, 0), (5, 1)] {
            registers.write_sgpr(Sgpr(reg), arena.int(word)).unwrap();
        }
        let name = arena.intern_string("a");
        let symbolic = arena.input_element(name, 0);
        registers.write_vgpr(3, Vgpr(6), symbolic).unwrap();

        let a = [1, 2].map(|reg| Vop3Src::Vgpr(Vgpr(reg)));
        let b = [4, 5].map(|reg| Vop3Src::Sgpr(Sgpr(reg)));
        let same = [5, 0xffff_ffff].map(Vop3Src::Inline);
        let mut compared = |op, signedness, src0, src1| {
            let predicate = evaluate_cmp64(&mut arena, &registers, 3, op, signedness, src0, src1);
            predicate.map(|predicate| arena.display_expr(predicate))
        };
        let expected = [
            (CmpPredicate::Lt, [true, false, false]),
            (CmpPredicate::Eq, [false, false, true]),
            (CmpPredicate::Le, [true, false, true]),
            (CmpPredicate::Gt, [false, true, false]),
            (CmpPredicate::Ne, [true, true, false]),
            (CmpPredicate::Ge, [false, true, true]),
        ];
        for (op, [signed, unsigned, equal]) in expected {
            let below = compared(op, Signedness::Signed, a, b).unwrap();
            assert_eq!(below, signed.to_string());
            let above = compared(op, Signedness::Unsigned, a, b).unwrap();
            assert_eq!(above, unsigned.to_string());
            let constant = compared(op, Signedness::Signed, a, same).unwrap();
            assert_eq!(constant, equal.to_string());
        }

        // A comparison needs every word's bits.
        let unknown = [Vop3Src::Vgpr(Vgpr(6)), Vop3Src::Vgpr(Vgpr(2))];
        let refused = compared(CmpPredicate::Eq, Signedness::Unsigned, unknown, b);
        assert_eq!(refused, Err(EvalError::SymbolicWord { lane: 3 }));
    }

    #[test]
    fn multiplies_floats_as_reals() {
        let mut arena = ExprArena::new();
        let name = arena.intern_string("a");
        let [x, y] = [0, 1].map(|index| arena.input_element(name, index));
        let two = arena.int(0x4000_0000);

        let product = float_op(&mut arena, BinOp::MulF32, x, y).unwrap();
        assert_eq!(product, "(a[0] * a[1])");
        let doubled = float_op(&mut arena, BinOp::MulF32, two, x).unwrap();
        assert_eq!(doubled, "(2 * a[0])");
    }

    #[test]
    fn takes_the_minimum_and_maximum_of_floats() {
        let mut arena = ExprArena::new();
        let name = arena.intern_string("a");
        let x = arena.input_element(name, 0);
        let zero = arena.int(0);

        let max = float_op(&mut arena, BinOp::MaxF32, zero, x).unwrap();
        assert_eq!(max, "max(0, a[0])");
        let min = float_op(&mut arena, BinOp::MinF32, zero, x).unwrap();
        assert_eq!(min, "min(0, a[0])");
    }

    #[test]
    fn adds_floats_as_reals() {
        let mut arena = ExprArena::new();
        let name = arena.intern_string("a");
        let [x, y] = [0, 1].map(|index| arena.input_element(name, index));
        let [one, half, nan] = [0x3f80_0000, 0x3f00_0000, 0x7fc0_0000].map(|bits| arena.int(bits));

        // A symbolic word is a real; a concrete word is the float its bits encode.
        assert_eq!(sum(&mut arena, x, y).unwrap(), "(a[0] + a[1])");
        assert_eq!(sum(&mut arena, x, half).unwrap(), "(a[0] + 0.5)");
        assert_eq!(sum(&mut arena, one, half).unwrap(), "(1 + 0.5)");

        let invalid = EvalError::InvalidFloatVgpr {
            lane: 3,
            reg: Vgpr(2),
        };
        assert_eq!(sum(&mut arena, x, nan), Err(invalid));
    }

    #[test]
    fn subtracts_the_second_float_from_the_first() {
        let mut arena = ExprArena::new();
        let name = arena.intern_string("a");
        let [x, y] = [0, 1].map(|index| arena.input_element(name, index));
        let two = arena.int(0x4000_0000);

        let difference = float_op(&mut arena, BinOp::SubF32, x, y).unwrap();
        assert_eq!(difference, "(a[0] - a[1])");
        let from_two = float_op(&mut arena, BinOp::SubF32, two, x).unwrap();
        assert_eq!(from_two, "(2 - a[0])");
    }

    #[test]
    fn subtracts_the_first_float_from_the_second() {
        let mut arena = ExprArena::new();
        let name = arena.intern_string("a");
        let [x, y] = [0, 1].map(|index| arena.input_element(name, index));

        let difference = float_op(&mut arena, BinOp::SubRevF32, x, y).unwrap();
        assert_eq!(difference, "(a[1] - a[0])");
    }

    /// `op` of a constant first source and `value` in one lane.
    fn word_op(arena: &mut ExprArena, op: BinOp, constant: u32, value: u32) -> Option<i64> {
        let mut registers = WaveRegisters::default();
        let word = arena.int(i64::from(value));
        registers.write_vgpr(3, Vgpr(1), word).unwrap();

        let (constant, value) = (Vop3Src::Inline(constant), Vop3Src::Vgpr(Vgpr(1)));
        let result = evaluate_bin_op(arena, &registers, 3, op, constant, value).unwrap();
        arena.as_int_const(result)
    }

    #[test]
    fn shifts_right_logically_by_the_low_five_bits() {
        let mut arena = ExprArena::new();
        let mut shifted = |value, count| word_op(&mut arena, BinOp::LShrRev32, count, value);

        assert_eq!(shifted(0x8000_0010, 2), Some(0x2000_0004));
        assert_eq!(shifted(0x8000_0010, 34), Some(0x2000_0004));
        assert_eq!(shifted(0x8000_0010, 32), Some(0x8000_0010));
        assert_eq!(shifted(0x8000_0000, 31), Some(1));
    }

    #[test]
    fn moves_a_word_whatever_it_holds() {
        let mut arena = ExprArena::new();
        let name = arena.intern_string("a");
        let element = arena.input_element(name, 4);
        let mut registers = WaveRegisters::default();
        registers.write_vgpr(3, Vgpr(1), element).unwrap();

        let mut moved = |src| {
            let result = evaluate_unary_op(&mut arena, &registers, 3, UnaryOp::Mov32, src);
            arena.display_expr(result.unwrap())
        };
        assert_eq!(moved(Vop3Src::Vgpr(Vgpr(1))), "a[4]");
        assert_eq!(moved(Vop3Src::Inline(7)), "7");
    }

    #[test]
    fn raises_two_to_a_float() {
        let mut arena = ExprArena::new();
        let name = arena.intern_string("a");
        let element = arena.input_element(name, 4);
        let mut registers = WaveRegisters::default();
        registers.write_vgpr(3, Vgpr(1), element).unwrap();

        let mut power = |src| {
            let result = evaluate_unary_op(&mut arena, &registers, 3, UnaryOp::Exp2F32, src);
            result.map(|value| arena.display_expr(value))
        };
        assert_eq!(power(Vop3Src::Vgpr(Vgpr(1))).unwrap(), "exp2(a[4])");
        assert_eq!(power(Vop3Src::Inline(0x4040_0000)).unwrap(), "exp2(3)");

        let nan = EvalError::InvalidFloatConstant(0x7fc0_0000);
        assert_eq!(power(Vop3Src::Inline(0x7fc0_0000)), Err(nan));
    }

    #[test]
    fn takes_the_reciprocal_of_a_float() {
        let mut arena = ExprArena::new();
        let name = arena.intern_string("a");
        let element = arena.input_element(name, 4);
        let mut registers = WaveRegisters::default();
        registers.write_vgpr(3, Vgpr(1), element).unwrap();

        let mut reciprocal = |src| {
            let result = evaluate_unary_op(&mut arena, &registers, 3, UnaryOp::RcpF32, src);
            arena.display_expr(result.unwrap())
        };
        assert_eq!(reciprocal(Vop3Src::Vgpr(Vgpr(1))), "rcp(a[4])");
        assert_eq!(reciprocal(Vop3Src::Inline(0x4080_0000)), "rcp(4)");
    }

    #[test]
    fn inverts_a_concrete_word() {
        let mut arena = ExprArena::new();
        let name = arena.intern_string("a");
        let element = arena.input_element(name, 4);
        let mut registers = WaveRegisters::default();
        registers.write_vgpr(3, Vgpr(1), element).unwrap();

        let mut not = |src| {
            let result = evaluate_unary_op(&mut arena, &registers, 3, UnaryOp::Not32, src);
            result.map(|value| arena.as_int_const(value))
        };
        assert_eq!(not(Vop3Src::Inline(0x8765_4321)), Ok(Some(0x789a_bcde)));
        assert_eq!(not(Vop3Src::Inline(0)), Ok(Some(0xffff_ffff)));

        let symbolic = Err(EvalError::SymbolicWord { lane: 3 });
        assert_eq!(not(Vop3Src::Vgpr(Vgpr(1))), symbolic);
    }

    #[test]
    fn converts_a_word_to_a_float_as_signed_or_unsigned() {
        let mut arena = ExprArena::new();
        let name = arena.intern_string("a");
        let element = arena.input_element(name, 4);
        let word = arena.int(0xffff_e000);
        let mut registers = WaveRegisters::default();
        registers.write_vgpr(3, Vgpr(1), element).unwrap();
        registers.write_sgpr(Sgpr(4), word).unwrap();

        let mut convert = |op, src| {
            let result = evaluate_unary_op(&mut arena, &registers, 3, op, src);
            result.map(|value| arena.display_expr(value))
        };
        let (literal, scalar) = (Vop3Src::Inline(0xffff_e000), Vop3Src::Sgpr(Sgpr(4)));
        assert_eq!(convert(UnaryOp::CvtF32I32, literal).unwrap(), "-8192");
        assert_eq!(convert(UnaryOp::CvtF32U32, literal).unwrap(), "4294959104");
        assert_eq!(convert(UnaryOp::CvtF32I32, scalar).unwrap(), "-8192");
        assert_eq!(convert(UnaryOp::CvtF32U32, scalar).unwrap(), "4294959104");

        let symbolic = Err(EvalError::SymbolicWord { lane: 3 });
        assert_eq!(
            convert(UnaryOp::CvtF32I32, Vop3Src::Vgpr(Vgpr(1))),
            symbolic
        );
        assert_eq!(
            convert(UnaryOp::CvtF32U32, Vop3Src::Vgpr(Vgpr(1))),
            symbolic
        );
    }

    #[test]
    fn truncates_a_float_toward_zero_and_clamps_it() {
        let mut arena = ExprArena::new();
        let registers = WaveRegisters::default();
        let mut convert = |op, bits| {
            let src = Vop3Src::Inline(bits);
            let result = evaluate_unary_op(&mut arena, &registers, 3, op, src).unwrap();
            arena.as_int_const(result)
        };

        // -15.5, then 2^31, -2^31 and +inf at the bounds of the i32 range.
        assert_eq!(convert(UnaryOp::CvtI32F32, 0xc178_0000), Some(0xffff_fff1));
        assert_eq!(convert(UnaryOp::CvtI32F32, 0x4f00_0000), Some(0x7fff_ffff));
        assert_eq!(convert(UnaryOp::CvtI32F32, 0xcf00_0000), Some(0x8000_0000));
        assert_eq!(convert(UnaryOp::CvtI32F32, 0x7f80_0000), Some(0x7fff_ffff));

        // -15.5, 15.5, 2^31, then 2^32 and +inf at the upper bound of the u32 range.
        assert_eq!(convert(UnaryOp::CvtU32F32, 0xc178_0000), Some(0));
        assert_eq!(convert(UnaryOp::CvtU32F32, 0x4178_0000), Some(15));
        assert_eq!(convert(UnaryOp::CvtU32F32, 0x4f00_0000), Some(0x8000_0000));
        assert_eq!(convert(UnaryOp::CvtU32F32, 0x4f80_0000), Some(0xffff_ffff));
        assert_eq!(convert(UnaryOp::CvtU32F32, 0x7f80_0000), Some(0xffff_ffff));
    }

    #[test]
    fn a_symbolic_float_has_no_integer_unless_it_is_rounded() {
        let mut arena = ExprArena::new();
        let name = arena.intern_string("a");
        let element = arena.input_element(name, 4);
        let rounded = arena.round_even(F32, element);
        let mut registers = WaveRegisters::default();
        registers.write_vgpr(3, Vgpr(1), element).unwrap();
        registers.write_vgpr(3, Vgpr(2), rounded).unwrap();

        let mut convert = |op, reg| {
            let src = Vop3Src::Vgpr(Vgpr(reg));
            let result = evaluate_unary_op(&mut arena, &registers, 3, op, src);
            result.map(|value| arena.display_expr(value))
        };
        let symbolic = Err(EvalError::SymbolicWord { lane: 3 });
        assert_eq!(convert(UnaryOp::CvtI32F32, 1), symbolic);
        assert_eq!(convert(UnaryOp::CvtU32F32, 1), symbolic);

        assert_eq!(convert(UnaryOp::CvtI32F32, 2).unwrap(), "rint(a[4])");
        assert_eq!(convert(UnaryOp::CvtU32F32, 2), symbolic);
    }

    /// `op` of three constant sources in one lane.
    fn ternary_op(arena: &mut ExprArena, op: TernaryOp, srcs: [u32; 3]) -> Option<i64> {
        let registers = WaveRegisters::default();
        let srcs = srcs.map(Vop3Src::Inline);
        let result = evaluate_ternary_op(arena, &registers, 3, op, srcs).unwrap();
        arena.as_int_const(result)
    }

    #[test]
    fn adds_then_shifts_left() {
        let mut arena = ExprArena::new();
        let mut add_lshl =
            |a, b, count| ternary_op(&mut arena, TernaryOp::AddLShl32, [a, b, count]);

        assert_eq!(add_lshl(3, 4, 2), Some(28));
        assert_eq!(add_lshl(3, 4, 34), Some(28));
        assert_eq!(add_lshl(0xffff_ffff, 5, 2), Some(16));
    }

    #[test]
    fn shifts_left_then_adds_or_ors() {
        let mut arena = ExprArena::new();
        let mut of = |op, srcs| ternary_op(&mut arena, op, srcs);

        assert_eq!(of(TernaryOp::LShlAdd32, [3, 2, 5]), Some(17));
        assert_eq!(of(TernaryOp::LShlAdd32, [3, 34, 5]), Some(17));
        let wrapped = of(TernaryOp::LShlAdd32, [0xffff_ffff, 4, 0x20]);
        assert_eq!(wrapped, Some(0x10));

        assert_eq!(of(TernaryOp::LShlOr32, [3, 4, 5]), Some(0x35));
        assert_eq!(of(TernaryOp::LShlOr32, [0x8000_0001, 33, 4]), Some(6));
    }

    #[test]
    fn combines_three_words() {
        let mut arena = ExprArena::new();
        let mut of = |op, srcs| ternary_op(&mut arena, op, srcs);

        assert_eq!(of(TernaryOp::Or3_32, [1, 2, 0x50]), Some(0x53));
        assert_eq!(of(TernaryOp::AndOr32, [0xff, 0x0f, 0x100]), Some(0x10f));
        assert_eq!(of(TernaryOp::Add3_32, [0xffff_ffff, 2, 3]), Some(4));
        assert_eq!(of(TernaryOp::Xad32, [0xff, 0x0f, 0xffff_ff10]), Some(0));

        // Each bit comes from the second source where the mask is set, else from the third.
        let inserted = of(TernaryOp::Bfi32, [0x00ff_ff00, 0x1234_5678, 0xabcd_ef01]);
        assert_eq!(inserted, Some(0xab34_5601));
    }

    #[test]
    fn extracts_a_bit_field_unsigned_or_signed() {
        let mut arena = ExprArena::new();
        let mut of = |op, srcs| ternary_op(&mut arena, op, srcs);

        // The offset and the width use their low five bits, so a width of 32 is 0.
        assert_eq!(of(TernaryOp::Bfe32, [0x1234_5678, 4, 8]), Some(0x67));
        assert_eq!(of(TernaryOp::Bfe32, [0x1234_5678, 36, 8]), Some(0x67));
        assert_eq!(of(TernaryOp::Bfe32, [0x1234_5678, 4, 32]), Some(0));
        assert_eq!(of(TernaryOp::Bfe32, [0xffff_ffff, 28, 8]), Some(0xf));

        // The field's top bit is its sign; a field past bit 31 is filled with the word's sign.
        assert_eq!(
            of(TernaryOp::BfeI32, [0x1234_5f78, 8, 4]),
            Some(0xffff_ffff)
        );
        assert_eq!(of(TernaryOp::BfeI32, [0x1234_5778, 8, 4]), Some(7));
        assert_eq!(of(TernaryOp::BfeI32, [0x1234_5f78, 8, 32]), Some(0));
        assert_eq!(
            of(TernaryOp::BfeI32, [0x8000_0000, 28, 8]),
            Some(0xffff_fff8)
        );
        assert_eq!(of(TernaryOp::BfeI32, [0x7000_0000, 28, 8]), Some(7));
    }

    #[test]
    fn shifts_a_word_pair_right_by_bits_or_bytes() {
        let mut arena = ExprArena::new();
        let mut of = |op, srcs| ternary_op(&mut arena, op, srcs);
        let (high, low) = (0x1234_5678, 0x9abc_def0);

        // The first source is the high word; the bit count uses its low five bits.
        let by_four = Some(0x89ab_cdef);
        assert_eq!(of(TernaryOp::AlignBit32, [high, low, 4]), by_four);
        assert_eq!(of(TernaryOp::AlignBit32, [high, low, 36]), by_four);
        assert_eq!(of(TernaryOp::AlignBit32, [high, low, 0]), Some(0x9abc_def0));

        // The byte count uses its low two bits.
        let by_a_byte = Some(0x789a_bcde);
        assert_eq!(of(TernaryOp::AlignByte32, [high, low, 1]), by_a_byte);
        assert_eq!(of(TernaryOp::AlignByte32, [high, low, 5]), by_a_byte);
        let by_three_bytes = Some(0x3456_789a);
        assert_eq!(of(TernaryOp::AlignByte32, [high, low, 3]), by_three_bytes);
    }

    #[test]
    fn multiplies_the_low_24_bits_as_unsigned_or_signed() {
        let mut arena = ExprArena::new();
        let mut product = |op, a, b| word_op(&mut arena, op, a, b);

        // A source's high byte is not read; 0xffffff squared is 0xfffffe000001.
        assert_eq!(product(BinOp::MulU32U24, 0xff00_0003, 5), Some(15));
        let square = product(BinOp::MulU32U24, 0xff_ffff, 0xff_ffff);
        assert_eq!(square, Some(0xfe00_0001));
        let high = product(BinOp::MulHiU32U24, 0xff_ffff, 0xff_ffff);
        assert_eq!(high, Some(0xffff));

        // As a signed 24-bit word 0xffffff is -1 and 0x800000 is -2^23, whose square is 2^46.
        assert_eq!(product(BinOp::MulI32I24, 0xff_ffff, 5), Some(0xffff_fffb));
        assert_eq!(product(BinOp::MulHiI32I24, 0xff_ffff, 5), Some(0xffff_ffff));
        assert_eq!(product(BinOp::MulI32I24, 0x80_0000, 0x80_0000), Some(0));
        let high = product(BinOp::MulHiI32I24, 0x80_0000, 0x80_0000);
        assert_eq!(high, Some(0x4000));
    }

    #[test]
    fn takes_the_minimum_maximum_and_median_of_three_words() {
        let mut arena = ExprArena::new();
        let mut of = |op, srcs| ternary_op(&mut arena, op, srcs);

        // 0xfffffffe is the largest of the three unsigned and, as -2, the smallest signed.
        let words = [5, 0xffff_fffe, 9];
        assert_eq!(of(TernaryOp::Min3U32, words), Some(5));
        assert_eq!(of(TernaryOp::Min3I32, words), Some(0xffff_fffe));
        assert_eq!(of(TernaryOp::Max3U32, words), Some(0xffff_fffe));
        assert_eq!(of(TernaryOp::Max3I32, words), Some(9));
        assert_eq!(of(TernaryOp::Med3U32, words), Some(9));
        assert_eq!(of(TernaryOp::Med3I32, words), Some(5));

        assert_eq!(of(TernaryOp::Med3U32, [7, 7, 2]), Some(7));
        assert_eq!(of(TernaryOp::Med3I32, [2, 7, 2]), Some(2));
    }

    #[test]
    fn takes_the_minimum_maximum_and_median_of_three_floats() {
        let mut arena = ExprArena::new();
        let name = arena.intern_string("a");
        let [x, y] = [0, 1].map(|index| arena.input_element(name, index));
        let mut registers = WaveRegisters::default();
        registers.write_vgpr(3, Vgpr(1), x).unwrap();
        registers.write_vgpr(3, Vgpr(2), y).unwrap();

        // A float operation reads a constant as the float its bits encode: 0x40000000 is 2.0.
        let two = Vop3Src::Inline(0x4000_0000);
        let srcs = [Vop3Src::Vgpr(Vgpr(1)), Vop3Src::Vgpr(Vgpr(2)), two];
        let mut of = |op| {
            let result = evaluate_ternary_op(&mut arena, &registers, 3, op, srcs).unwrap();
            arena.display_expr(result)
        };
        assert_eq!(of(TernaryOp::Min3F32), "min(min(a[0], a[1]), 2)");
        assert_eq!(of(TernaryOp::Max3F32), "max(max(a[0], a[1]), 2)");
        assert_eq!(of(TernaryOp::Med3F32), "med3(a[0], a[1], 2)");
    }

    #[test]
    fn multiplies_24_bit_words_then_adds_and_wraps() {
        let mut arena = ExprArena::new();
        let mut mad = |op, srcs| ternary_op(&mut arena, op, srcs);

        assert_eq!(mad(TernaryOp::MadU32U24, [0xff00_0003, 5, 7]), Some(22));
        let wrapped = mad(TernaryOp::MadU32U24, [0xff_ffff, 0xff_ffff, 0x0200_0000]);
        assert_eq!(wrapped, Some(1));

        assert_eq!(mad(TernaryOp::MadI32I24, [0xff_ffff, 5, 7]), Some(2));
        assert_eq!(
            mad(TernaryOp::MadI32I24, [0xff_ffff, 5, 3]),
            Some(0xffff_fffe)
        );
    }

    #[test]
    fn ands_ors_and_xors_words() {
        let mut arena = ExprArena::new();

        assert_eq!(word_op(&mut arena, BinOp::And32, 56, 0xffff_ffff), Some(56));
        assert_eq!(word_op(&mut arena, BinOp::And32, 56, 0x13), Some(0x10));

        assert_eq!(word_op(&mut arena, BinOp::Or32, 28, 0x60), Some(0x7c));
        assert_eq!(word_op(&mut arena, BinOp::Or32, 28, 0x14), Some(0x1c));

        assert_eq!(word_op(&mut arena, BinOp::Xor32, 64, 0x45), Some(5));
        assert_eq!(word_op(&mut arena, BinOp::Xor32, 64, 5), Some(0x45));
    }

    #[test]
    fn subtracts_the_first_source_from_the_second_and_wraps() {
        let mut arena = ExprArena::new();
        let mut difference = |value, first| word_op(&mut arena, BinOp::SubRevU32, first, value);

        assert_eq!(difference(40, 32), Some(8));
        assert_eq!(difference(5, 32), Some(0xffff_ffe5));
        assert_eq!(difference(0, 0xffff_ffff), Some(1));
    }

    #[test]
    fn adds_and_subtracts_words_and_wraps() {
        let mut arena = ExprArena::new();

        assert_eq!(word_op(&mut arena, BinOp::AddU32, 32, 8), Some(40));
        let wrapped = word_op(&mut arena, BinOp::AddU32, 0x12_3456, 0xffff_ffff);
        assert_eq!(wrapped, Some(0x12_3455));

        assert_eq!(word_op(&mut arena, BinOp::SubU32, 40, 8), Some(32));
        assert_eq!(word_op(&mut arena, BinOp::SubU32, 5, 7), Some(0xffff_fffe));
    }

    #[test]
    fn shifts_right_arithmetically_by_the_low_five_bits() {
        let mut arena = ExprArena::new();
        let mut shifted = |value, count| word_op(&mut arena, BinOp::AShrRevI32, count, value);

        assert_eq!(shifted(0x8000_0010, 2), Some(0xe000_0004));
        assert_eq!(shifted(0x8000_0010, 34), Some(0xe000_0004));
        assert_eq!(shifted(0x8000_0010, 32), Some(0x8000_0010));
        assert_eq!(shifted(0x4000_0010, 4), Some(0x0400_0001));
    }

    #[test]
    fn takes_the_minimum_and_maximum_of_words_as_signed_or_unsigned() {
        let mut arena = ExprArena::new();
        let mut of = |op| word_op(&mut arena, op, 0xffff_fffb, 7);

        // 0xfffffffb is -5 as a signed word.
        assert_eq!(of(BinOp::MinI32), Some(0xffff_fffb));
        assert_eq!(of(BinOp::MaxI32), Some(7));
        assert_eq!(of(BinOp::MinU32), Some(7));
        assert_eq!(of(BinOp::MaxU32), Some(0xffff_fffb));
    }

    #[test]
    fn rejects_a_symbolic_operand() {
        let mut arena = ExprArena::new();
        let name = arena.intern_string("in");
        let element = arena.input_element(name, 0);

        assert_eq!(
            shift(&mut arena, element, 2),
            Err(EvalError::SymbolicWord { lane: 3 })
        );
    }
}
