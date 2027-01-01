//! "Overdue amount: 0.00 EUR".

use std::{ops::Range, sync::LazyLock};

use crate::domain::expression::Expression;

/// The rest of a line, or the next cell of a table, that is nothing but zero.
/// "0 days left" and "0.5" are not.
static ZERO: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(
        r"^[^\n\d:.!?]{0,30}(?::[^\S\n]*\n?|\n)[^\S\n]*(?:\p{Sc}|\p{Lu}{3})?[^\S\n]*0(?:[.,]00?)?[^\S\n]*(?:\p{Sc}|\p{L}{1,4}\.?)?[^\S\n]*(?:\n|$)",
    )
    .expect("constant pattern")
});

/// Whether a table says that nothing is owed, right behind the words of a debt.
pub(crate) fn is_zero_owed(piece: &str, words: &Range<usize>) -> bool {
    piece
        .get(words.end..)
        .is_some_and(|rest| ZERO.is_match(rest))
}
