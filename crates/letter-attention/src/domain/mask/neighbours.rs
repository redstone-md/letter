//! Numbers that stand side by side and are one changing thing.

use std::sync::LazyLock;

use regex::Captures;

use super::{
    CHANGING,
    figures::{TELLING, ZERO},
};
use crate::domain::expression::Expression;

/// Numbers side by side, and "1 hour 5 min", which is a longer "55 min".
pub(super) static NEIGHBOURS: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(
        r"(?x)
        [\#\x{e000}]
        (?:\x20(?:day|hour|min),?(?:\x20(?:and|a|и|і|та))?\x20[\#\x{e000}])+\x20(hour|min|sec)\b
        |\#(?:[.,]?\s?\#)+
        ",
    )
    .expect("constant pattern")
});

/// The same with every number alike, also none at all and the whole. Only good
/// for finding what resembles a text, never for lowering a mail.
pub(crate) fn loosened(mask: &str) -> String {
    if !mask.contains(TELLING) {
        return mask.to_owned();
    }
    let alike = mask.replace(TELLING, "#");
    NEIGHBOURS.replace_all(&alike, joined).into_owned()
}

/// What stands for numbers side by side.
pub(super) fn joined(numbers: &Captures<'_>) -> String {
    let sign = if numbers[0].contains(CHANGING) {
        CHANGING
    } else {
        ZERO
    };
    match numbers.get(1) {
        Some(unit) => format!("{sign} {}", unit.as_str()),
        None => sign.to_string(),
    }
}
