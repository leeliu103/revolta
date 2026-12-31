//! Vector ALU arithmetic: the value of a binary operation in one lane.

use revolta_expr::symbolic_full::{ExprArena, ExprId, Type, Width};

use crate::ir::{BinOp, Vop3Src};

use super::EvalError;
use super::wave::{WaveRegisters, concrete_word};

const B32: Type = Type::Bits(Width(32));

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
