//! The line at the foot that says who owns the text: "Copyright © 2026 Host".
//! It is no reason, and the sign and a year are the same in every language. The
//! bare word is no sign: "Copyright 2026 infringement case".

use std::{ops::Range, sync::LazyLock};

use letter_core::MessageContent;

use crate::{
    domain::expression::Expression,
    model::finding::{Finding, Loss, What},
};

/// A longer line is text. In bytes.
const LONGEST: usize = 300;
/// A foot stands below something. A law firm that writes under its own mark, with
/// at most a greeting before it, means what it says. In bytes.
const LEAST_ABOVE: usize = 16;

/// A line that begins with the sign, perhaps after a word or two, a year beside it.
static MARK: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(r"(?im)^[^\S\n]*(?:\p{L}+[^\S\n]+){0,2}(?:©|\(c\))[^\S\n]*(?:19|20)\d\d")
        .expect("constant pattern")
});

/// The line of each mark, up to a colon: "Photo © 2024 Mira Holt: used on your
/// site without permission". The next line may say anything.
fn imprints(text: &str) -> Vec<Range<usize>> {
    MARK.find_iter(text)
        .filter(|found| text[..found.start()].trim().len() >= LEAST_ABOVE)
        .map(|found| {
            let rest = &text[found.end()..];
            let line = rest.lines().next().unwrap_or_default();
            let foot = line.find(':').unwrap_or(line.len()).min(LONGEST);
            found.start()..found.end() + foot
        })
        .collect()
}

/// Drops the words of rights and courts there. A lock, a debt or a date counts
/// wherever it stands.
pub fn without_imprint(content: &MessageContent, findings: &mut Vec<Finding>) {
    for part in &content.alternatives {
        let ranges = imprints(&part.text);
        findings.retain(|found| {
            let source = found.source;
            let is_inside = |it: &Range<usize>| it.start <= source.start && source.end <= it.end;
            !(matches!(found.what, What::Loss(Loss::Abuse | Loss::Legal))
                && source.part == part.kind.into()
                && ranges.iter().any(is_inside))
        });
    }
}
