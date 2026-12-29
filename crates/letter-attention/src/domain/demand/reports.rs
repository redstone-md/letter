//! Reports of programs about their own work.

use letter_core::SectionKind;

use super::{
    findings::Found,
    lexicon::{Lexicon, Topic},
    zones::Zone,
};
use crate::{
    domain::structure::fault,
    model::finding::{Finding, Loss, What},
};

/// The failed work that a program reports. An answer such as "Re: Build
/// failed" only talks about a report.
pub fn faults(lexicon: &Lexicon, zones: &[Zone<'_>], is_over: bool) -> Vec<Finding> {
    let is_reply = |zone: &Zone<'_>| zone.is_subject() && lexicon.is_reply(&zone.text);
    if zones.iter().any(is_reply) {
        return Vec::new();
    }
    let what = if is_over {
        What::Withdrawn
    } else {
        What::Loss(Loss::Fault)
    };
    let new = zones.iter().filter(|zone| zone.kind == SectionKind::Newest);
    new.flat_map(|zone| {
        let mut found = Found::new(zone);
        for (offset, piece) in &zone.pieces {
            if let Some(words) = fault(piece) {
                found.add_bytes(what.clone(), offset + words.start..offset + words.end);
            }
        }
        found.findings
    })
    .collect()
}

/// "We have told the customer. You don't have to do anything." With an "if" in
/// the sentence it is no promise.
pub fn needs_nothing(lexicon: &Lexicon, zones: &[Zone<'_>]) -> bool {
    let mut new = zones.iter().filter(|zone| zone.is_new_text());
    new.any(|zone| {
        let text = &zone.text;
        let conditions = lexicon.find(Topic::Condition, text);
        lexicon.find(Topic::NoAction, text).iter().any(|words| {
            let sentence = text.sentence_of(*words);
            !conditions
                .iter()
                .any(|condition| text.sentence_of(*condition) == sentence)
        })
    })
}
