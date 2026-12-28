//! Pictures that are the message: "this came for you today", and a photograph
//! of a letter.

use std::collections::HashSet;

use letter_core::{Gap, MessageContent, PortError};

use super::reading::{SHORT_TEXT, own_text};
use crate::{
    domain::texts::pictures_of,
    model::{evidence::Evidence, parties::Party},
    ports::history::History,
};

/// Smaller pictures are logos and icons. A photograph on which words can be
/// read is larger.
const SMALLEST: u64 = 20_000;
/// Earlier texts whose pictures are compared.
const MOST_TEXTS: usize = 100;

/// Sizes of the pictures that came from here before. The logo below a name is
/// the same file every time.
pub(super) fn seen_before(
    evidence: &Evidence,
    party: &Party,
    history: &dyn History,
) -> Result<HashSet<u64>, PortError> {
    if pictures_of(&evidence.content).all(|picture| picture.size < SMALLEST) {
        return Ok(HashSet::new());
    }
    let texts = history.texts_of(party, evidence.seen_from(), MOST_TEXTS)?;
    let sizes = texts.into_iter().flat_map(|text| text.print.picture_sizes);
    Ok(sizes.collect())
}

/// Letter cannot read a picture, so with little text beside it the mail is not
/// understood.
pub(super) fn gaps(content: &MessageContent, seen: &HashSet<u64>) -> Vec<Gap> {
    if own_text(content) >= SHORT_TEXT {
        return Vec::new();
    }
    pictures_of(content)
        .filter(|picture| picture.size >= SMALLEST && !seen.contains(&picture.size))
        .map(|picture| Gap::File(picture.name.clone()))
        .filter(|gap| !content.gaps.contains(gap))
        .collect()
}
