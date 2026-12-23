//! Word selects: a select between two words under a symbolic condition, each branch a concrete
//! word or another word select. Every lane's bits are known, but only the instruction reading
//! them says whether they are a float or an integer, so readers handle them branch by branch.

use revolta_expr::symbolic_full::{ExprArena, ExprId, ExprNode, Type, Width};

const B32: Type = Type::Bits(Width(32));

/// The condition and branches of a word select.
pub(super) fn word_select(arena: &ExprArena, value: ExprId) -> Option<(ExprId, ExprId, ExprId)> {
    let ExprNode::Select(condition, then, otherwise) = *arena.value_node(value) else {
        return None;
    };
    (is_word(arena, then) && is_word(arena, otherwise)).then_some((condition, then, otherwise))
}

/// Whether `value` holds known bits: a concrete word or a word select, never a symbolic real.
pub(super) fn is_word(arena: &ExprArena, value: ExprId) -> bool {
    arena.as_int_const(value).is_some() || word_select(arena, value).is_some()
}

/// `condition ? b : a` for two words: the word when both are the same concrete word, else a
/// word select. `None` unless both are words.
pub(super) fn select_words(
    arena: &mut ExprArena,
    condition: ExprId,
    a: ExprId,
    b: ExprId,
) -> Option<ExprId> {
    if !is_word(arena, a) || !is_word(arena, b) {
        return None;
    }
    if let (Some(x), Some(y)) = (arena.as_int_const(a), arena.as_int_const(b))
        && x == y
    {
        return Some(a);
    }
    Some(arena.select(B32, condition, b, a))
}
