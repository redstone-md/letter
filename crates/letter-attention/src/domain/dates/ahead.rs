//! Days that are named without a demand.

use super::{Clock, Reader, accept::Context, marks::Marks};
use crate::{
    domain::demand::{Hits, Span},
    model::finding::Language,
};

/// Named days that lie ahead, whatever they are for. Those of a sale, a parcel
/// or a promise of the sender are left out, and so is "Friday".
pub fn days_ahead(hits: &Hits<'_>, clock: &Clock, language: Option<Language>) -> Vec<Span> {
    let marks = Marks::find(hits.lexicon, hits.text);
    let reader = Reader::new(hits, clock, language, &marks);
    let context = Context::new(hits);
    let mut found = Vec::new();
    reader.each(|_, meaning, words| {
        if reader.is_ahead(meaning) && !context.is_harmless(words) {
            found.push(words);
        }
    });
    found
}
