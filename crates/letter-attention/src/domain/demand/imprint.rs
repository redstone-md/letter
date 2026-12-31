//! The line at the foot that says who owns the text: "Copyright © 2026 Host".
//! It is no reason, and the sign and a year are the same in every language. The
//! bare word is no sign: "Copyright 2026 infringement case".

use std::{ops::Range, sync::LazyLock};

use letter_core::MessageContent;

use crate::{
    domain::expression::Expression,
    model::finding::{Finding, Loss, What},
};

/// The address below the mark, and no more: a paragraph that goes on is text.
/// In bytes.
const LONGEST: usize = 300;

/// A line that begins with the sign, perhaps after a word or two, a year beside it.
static MARK: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(r"(?im)^[^\S\n]*(?:\p{L}+[^\S\n]+){0,2}(?:©|\(c\))[^\S\n]*(?:19|20)\d\d")
        .expect("constant pattern")
});

fn imprints(text: &str) -> Vec<Range<usize>> {
    MARK.find_iter(text)
        .map(|found| {
            let rest = &text[found.end()..];
            let end = rest.find("\n\n").unwrap_or(rest.len()).min(LONGEST);
            found.start()..found.end() + end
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
