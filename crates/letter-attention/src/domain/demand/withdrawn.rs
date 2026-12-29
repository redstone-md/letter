//! Losses that the form of the mail takes back.

use std::ops::Range;

use letter_core::TextPart;

use super::{hits::Hits, lexicon::Lexicon, tokens::Span, topic::Topic, zones::Zone};
use crate::{
    domain::structure::{is_cited, is_zero_owed},
    model::finding::{Finding, Loss, What},
};

/// Takes the losses out of `hits` that are none: a debt of zero, a threat that
/// is only quoted, a fault that is over. The last two are returned, because
/// their words must keep the mail in sight.
///
/// A person who quotes a threat may well mean it, so only quotations in the
/// mail of a machine or a mailing list are taken for headlines.
pub fn withdraw(
    hits: &mut Hits<'_>,
    zone: &Zone<'_>,
    by_machine: bool,
    is_over: bool,
) -> Vec<Span> {
    let mut withdrawn = Vec::new();
    hits.losses.retain(|(loss, words)| {
        let source = zone.text.source(*words);
        let place = zone.place_of(&source);
        let is_debt = matches!(loss, Loss::Overdue | Loss::Legal);
        if is_debt
            && place
                .as_ref()
                .is_some_and(|(piece, at)| is_zero_owed(piece, at))
        {
            return false;
        }
        let is_past = is_over && *loss == Loss::PaymentFailed;
        let is_headline = by_machine && place.is_some_and(|(piece, at)| is_cited(piece, &at));
        if is_past || is_headline {
            withdrawn.push(*words);
            return false;
        }
        true
    });
    withdrawn
}

/// "Your account was deleted" over a text that says "as you asked". The end in
/// the subject is then no loss, but it stays in sight. Another loss or a demand
/// in the text means that more has happened than the reader asked for.
pub fn ordered(lexicon: &Lexicon, zones: &[Zone<'_>], findings: &mut [Finding]) {
    let is_end = |found: &Finding| {
        matches!(
            found.what,
            What::Loss(Loss::Suspended | Loss::Closed | Loss::Expires)
        )
    };
    let is_subject = |found: &Finding| found.source.part == TextPart::Subject;
    if !findings
        .iter()
        .any(|found| is_subject(found) && is_end(found))
    {
        return;
    }
    let mut new = zones.iter().filter(|zone| zone.is_new_text());
    let says_so = new.any(|zone| lexicon.has(Topic::AsAsked, &zone.text));
    let is_more = |found: &Finding| {
        let is_loss = matches!(found.what, What::Loss(_) | What::Demand);
        found.counts && is_loss && !(is_subject(found) && is_end(found))
    };
    if !says_so || findings.iter().any(is_more) {
        return;
    }
    for found in findings.iter_mut() {
        if is_subject(found) && is_end(found) {
            found.what = What::Withdrawn;
        }
    }
}

impl<'a> Zone<'a> {
    /// The piece that holds these bytes of the source, and where in it.
    fn place_of(&self, source: &Range<usize>) -> Option<(&'a str, Range<usize>)> {
        self.pieces.iter().find_map(|(offset, piece)| {
            let start = source.start.checked_sub(*offset)?;
            let end = source.end.checked_sub(*offset)?;
            (end <= piece.len()).then_some((*piece, start..end))
        })
    }
}
