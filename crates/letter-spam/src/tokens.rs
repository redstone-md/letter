use std::collections::BTreeSet;

use unicode_segmentation::UnicodeSegmentation;

use crate::SpamEvidence;

const MIN_WORD_LENGTH: usize = 3;
const MAX_WORD_LENGTH: usize = 24;
/// Long newsletters would otherwise dominate the model.
const MAX_BODY_WORDS: usize = 600;

/// Distinct features of a message. Prefixes keep a word in the subject apart
/// from the same word in the body.
pub(crate) fn tokenize(evidence: &SpamEvidence<'_>) -> BTreeSet<String> {
    let sender = evidence.sender.to_lowercase();
    let mut tokens = BTreeSet::from([format!("from:{sender}")]);
    if let Some((_, domain)) = sender.rsplit_once('@') {
        tokens.insert(format!("domain:{domain}"));
    }
    tokens.extend(words(evidence.subject).map(|word| format!("subject:{word}")));
    tokens.extend(words(evidence.body).take(MAX_BODY_WORDS));
    tokens
}

fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.unicode_words()
        .map(str::to_lowercase)
        .filter(|word| (MIN_WORD_LENGTH..=MAX_WORD_LENGTH).contains(&word.chars().count()))
}
