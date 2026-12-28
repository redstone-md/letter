//! Questions outside quotes and signature.

use super::demand::{Lexicon, Span, Text, Topic};

/// The sentences that end with a question mark, in any language.
///
/// `by_machine` leaves out what forms add at their end, such as "Need help?".
/// From a person the same words are a question.
pub fn questions(lexicon: &Lexicon, text: &Text, by_machine: bool) -> Vec<Span> {
    let service = if by_machine {
        lexicon.find(Topic::ServiceQuestion, text)
    } else {
        Vec::new()
    };
    let disclaimers = lexicon.find(Topic::Disclaimer, text);
    let word = |index: usize| text.word(index).unwrap_or_default();
    (0..text.sentences())
        .filter_map(|index| {
            let mut sentence = text.sentence(index);
            let mark = sentence.clone().rfind(|index| word(*index) == "?")?;
            // Question marks alone are letters that were lost on the way.
            let first = sentence.find(|index| word(*index).contains(char::is_alphabetic))?;
            (first < mark).then_some(Span { first, last: mark })
        })
        .filter(|span| {
            let is_service = service
                .iter()
                .any(|known| known.first <= span.first + 1 && known.last + 1 >= span.last);
            let is_disclaimer = disclaimers.iter().any(|known| known.overlaps(*span));
            !(is_service || is_disclaimer)
        })
        .collect()
}
