//! Losses that the form of the mail takes back.

use std::ops::Range;

use super::{hits::Hits, tokens::Span, zones::Zone};
use crate::{
    domain::structure::{is_cited, is_zero_owed},
    model::finding::Loss,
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
