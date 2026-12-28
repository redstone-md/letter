//! The sentences of a mail, each with what its words sound like.
//!
//! "Ihr Konto wird gesperrt" in the middle of an English letter is too little
//! to change what the letter sounds like, and it is all that matters in it.

use std::collections::HashSet;

use letter_core::{MessageContent, SectionKind};

use super::{
    detector::Detector,
    parts::{is_word, split},
    tally::Tally,
};
use crate::domain::demand::examined;

/// The order in which a mail is read. The subject counts as new text.
pub(super) const KINDS: [SectionKind; 5] = [
    SectionKind::Newest,
    SectionKind::Forwarded,
    SectionKind::Quoted,
    SectionKind::Evidence,
    SectionKind::Signature,
];
/// Words of one part that are looked at together: a longer paragraph is
/// several parts.
const WORDS: usize = 120;

pub(super) struct Passage<'a> {
    pub(super) words: Vec<&'a str>,
    pub(super) kind: SectionKind,
    /// The paragraph it stands in, or a part of a long one.
    pub(super) part: usize,
    pub(super) tally: Tally,
    /// Words that begin with a small letter, which names do not.
    pub(super) small: usize,
}

/// Every sentence of the text that the rules examine. What the text and the
/// HTML version have in common is read once.
pub(super) fn passages<'a>(
    content: &'a MessageContent,
    detector: &'a Detector,
) -> Vec<Passage<'a>> {
    let mut reader = Reader {
        detector,
        known: HashSet::new(),
        found: Vec::new(),
        part: 0,
        words: 0,
    };
    reader.paragraph(&content.subject, SectionKind::Newest);
    for kind in KINDS {
        for alternative in &content.alternatives {
            for (_, piece) in examined(alternative.pieces(kind).collect()) {
                for paragraph in piece.split("\n\n") {
                    reader.paragraph(paragraph, kind);
                }
            }
        }
    }
    reader.found
}

struct Reader<'a> {
    detector: &'a Detector,
    known: HashSet<Vec<&'a str>>,
    found: Vec<Passage<'a>>,
    part: usize,
    /// How many words the open part has.
    words: usize,
}

impl<'a> Reader<'a> {
    fn paragraph(&mut self, text: &'a str, kind: SectionKind) {
        self.next_part();
        for line in text.lines() {
            let mut sentence: Vec<&str> = Vec::new();
            for word in line.split_whitespace() {
                if is_word(&word) {
                    sentence.extend(split(word));
                }
                if word.ends_with(['.', '!', '?', ':', ';', '…']) {
                    self.sentence(std::mem::take(&mut sentence), kind);
                }
            }
            self.sentence(sentence, kind);
        }
    }

    fn sentence(&mut self, words: Vec<&'a str>, kind: SectionKind) {
        if words.is_empty() || self.known.contains(&words) {
            return;
        }
        for some in words.chunks(WORDS) {
            if self.words + some.len() > WORDS {
                self.next_part();
            }
            self.words += some.len();
            let is_small = |word: &&&str| word.starts_with(char::is_lowercase);
            self.found.push(Passage {
                words: some.to_vec(),
                kind,
                part: self.part,
                tally: self.detector.count(some.iter().copied()),
                small: some.iter().filter(is_small).count(),
            });
        }
        self.known.insert(words);
    }

    fn next_part(&mut self) {
        self.part += 1;
        self.words = 0;
    }
}
