//! Vector ALU arithmetic: the value of a unary, binary or ternary operation in one
//! lane.

use revolta_expr::symbolic_full::{self, ExprArena, ExprId, Type, Width};

use crate::ir::{BinOp, DualHalf, TernaryOp, UnaryOp, Vgpr, Vop3Src};

use super::EvalError;
use super::wave::{WaveRegisters, concrete_word};

const B32: Type = Type::Bits(Width(32));
const U32: Type = Type::Int(symbolic_full::Signedness::Unsigned, Width(32));

/// `src0 op src1` in `lane`, each source read as a word.
pub(super) fn evaluate_bin_op(
    arena: &mut ExprArena,
    registers: &WaveRegisters,
    lane: usize,
    op: BinOp,
    src0: Vop3Src,
    src1: Vop3Src,
) -> Result<ExprId, EvalError> {
    let a = registers.read_src(arena, lane, src0)?;
    let b = registers.read_src(arena, lane, src1)?;

    // Integer operations need concrete words: a symbolic value is a float, without known bits.
    concrete_words(arena, lane, [a, b])?;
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
    })
}

/// `op src` in `lane`, the source read as a word.
pub(super) fn evaluate_unary_op(
    arena: &mut ExprArena,
    registers: &WaveRegisters,
    lane: usize,
    op: UnaryOp,
    src: Vop3Src,
) -> Result<ExprId, EvalError> {
    let a = registers.read_src(arena, lane, src)?;

    Ok(match op {
        UnaryOp::Mov32 => a,
    })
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
    };
    Ok((half.dst(), value))
}

/// `op(srcs)` in `lane`, each source read as a word.
pub(super) fn evaluate_ternary_op(
    arena: &mut ExprArena,
    registers: &WaveRegisters,
    lane: usize,
    op: TernaryOp,
    srcs: [Vop3Src; 3],
) -> Result<ExprId, EvalError> {
    let [a, b, c] = srcs.map(|src| registers.read_src(arena, lane, src));
    let (a, b, c) = (a?, b?, c?);

    // Integer operations need concrete words: a symbolic value is a float, without known bits.
    concrete_words(arena, lane, [a, b, c])?;
    Ok(match op {
        TernaryOp::LShlOr32 => {
            let shifted = shl32(arena, a, b);
            arena.bit_or(B32, shifted, c)
        }
        TernaryOp::AndOr32 => {
            let masked = arena.bit_and(B32, a, b);
            arena.bit_or(B32, masked, c)
        }
        TernaryOp::BfeI32 => {
            fold_concrete_words(arena, lane, [a, b, c], |[a, b, c]| bfe_i32(a, b, c))?
        }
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
    use crate::ir::Vgpr;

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

    /// `op` of three constant sources in one lane.
    fn ternary_op(arena: &mut ExprArena, op: TernaryOp, srcs: [u32; 3]) -> Option<i64> {
        let registers = WaveRegisters::default();
        let srcs = srcs.map(Vop3Src::Inline);
        let result = evaluate_ternary_op(arena, &registers, 3, op, srcs).unwrap();
        arena.as_int_const(result)
    }

    #[test]
    fn shifts_or_masks_a_word_then_ors_another() {
        let mut arena = ExprArena::new();
        let mut of = |op, srcs| ternary_op(&mut arena, op, srcs);

        // A shift uses its count's low five bits: 33 shifts by one.
        assert_eq!(of(TernaryOp::LShlOr32, [3, 4, 5]), Some(0x35));
        assert_eq!(of(TernaryOp::LShlOr32, [0x8000_0001, 33, 4]), Some(6));
        assert_eq!(of(TernaryOp::AndOr32, [0xff, 0x0f, 0x100]), Some(0x10f));
    }

    #[test]
    fn extracts_a_signed_bit_field() {
        let mut arena = ExprArena::new();
        let mut field = |srcs| ternary_op(&mut arena, TernaryOp::BfeI32, srcs);

        // The field's top bit is its sign: a field of one bit is 0 or -1.
        assert_eq!(field([0x1234_5f78, 8, 4]), Some(0xffff_ffff));
        assert_eq!(field([0x1234_5778, 8, 4]), Some(7));
        assert_eq!(field([0x10, 4, 1]), Some(0xffff_ffff));
        assert_eq!(field([0xef, 4, 1]), Some(0));
        // A field past bit 31 is filled with the word's sign.
        assert_eq!(field([0x8000_0000, 28, 8]), Some(0xffff_fff8));
        assert_eq!(field([0x7000_0000, 28, 8]), Some(7));
        // The offset and the width use their low five bits, so a width of 32 is 0.
        assert_eq!(field([0x1234_5f78, 40, 36]), Some(0xffff_ffff));
        assert_eq!(field([0x1234_5f78, 8, 32]), Some(0));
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
    fn adds_words_and_wraps() {
        let mut arena = ExprArena::new();

        assert_eq!(word_op(&mut arena, BinOp::AddU32, 32, 8), Some(40));
        let wrapped = word_op(&mut arena, BinOp::AddU32, 0x12_3456, 0xffff_ffff);
        assert_eq!(wrapped, Some(0x12_3455));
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
