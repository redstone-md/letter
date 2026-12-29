//! Whether a mail is certainly in a language that no pack knows.
//!
//! The user is told so, and is not told it of a price list, a short note or a
//! mail in two languages that Letter does know.

use super::{
    PARAGRAPH,
    detector::{Detector, Opinion},
    judge::sample,
    parts::{letters, split},
    signs::{is_spaceless, is_spelled_out},
    statistics::{Guess, Statistics},
};

/// With fewer letters nothing is certain.
const SENTENCE: usize = 60;

/// Asked only when no pack heard its own language in everything.
pub(super) fn is_outside(
    detector: &Detector,
    paragraphs: &[String],
    whole: &str,
    opinion: &Opinion,
) -> bool {
    let words: Vec<&str> = whole.split_whitespace().collect();
    if is_spelled_out(split(whole)) {
        return false;
    }
    // A sentence in signs that stand for words has few of them.
    let is_long = letters(paragraphs) >= SENTENCE || is_spaceless(&words);
    if is_long && is_unknown(whole, opinion) {
        return true;
    }
    let long = paragraphs
        .iter()
        .filter(|text| letters(std::slice::from_ref(text)) >= PARAGRAPH);
    long.take(200)
        .any(|text| is_unknown(text, &detector.hear(split(text))))
}

/// The statistics are sure of another language, and the frequent words of the
/// known ones say nothing against it: Azerbaijani looks like Turkish to one of
/// the two and Afrikaans like Dutch to the other.
fn is_unknown(text: &str, opinion: &Opinion) -> bool {
    let statistics = Statistics::of(sample(text));
    !opinion.is_strong()
        && statistics.is_reliable()
        && matches!(statistics.guess(), Some(Guess::Foreign))
}
