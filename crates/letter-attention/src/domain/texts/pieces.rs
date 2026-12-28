//! The units of a print, and where in them the mail asks for something.

use letter_core::{Alternative, MessageContent, TextPart};
use sha2::{Digest, Sha256};

use crate::{
    domain::mask::{Masker, is_label, is_mark},
    model::{
        finding::{Finding, What},
        text::{TextPrint, Unit},
    },
};

/// Notices are short. More units than this are not compared.
const MOST_UNITS: usize = 200;
/// Stands between subject and text. No mask contains it.
const BREAK: &str = "\u{0}";
/// A place that was not found.
const NOWHERE: u32 = u32::MAX;

/// Subject and text of one alternative as units.
pub(super) struct Pieces {
    subject: Vec<String>,
    text: Vec<String>,
}

impl Pieces {
    pub fn new(subject: Vec<String>, text: Vec<String>) -> Self {
        Self { subject, text }
    }

    pub fn write(
        &self,
        print: &mut TextPrint,
        content: &MessageContent,
        part: &Alternative,
        findings: &[Finding],
        masker: &Masker,
    ) {
        if self.subject.len() + self.text.len() >= MOST_UNITS {
            return;
        }
        let subject = self.subject.iter().map(String::as_str);
        let all = subject.chain([BREAK]);
        let all = all.chain(self.text.iter().map(String::as_str));
        print.units = all.map(unit).collect();
        let part = TextPart::from(part.kind);
        for finding in findings
            .iter()
            .filter(|found| found.counts && asks(&found.what))
        {
            let (units, offset) = match finding.source.part {
                TextPart::Subject => (&self.subject, 0),
                own if own == part => (&self.text, self.subject.len() + 1),
                _ => continue,
            };
            let words = content
                .text_of(finding.source.part)
                .and_then(|text| text.get(finding.source.start..finding.source.end));
            let words = masker.units(words.unwrap_or_default()).join(" ");
            print.asking.extend(places_of(&words, units, offset));
        }
        print.asking.sort_unstable();
        print.asking.dedup();
    }
}

/// Every unit in which some of the words stand.
fn places_of(words: &str, units: &[String], offset: usize) -> Vec<u32> {
    let words = words.trim_matches(|sign: char| !is_mark(sign));
    let text = units.join(" ");
    let mut places = Vec::new();
    if !words.is_empty() {
        for (start, found) in text.match_indices(words) {
            let mut end = 0;
            for (at, unit) in units.iter().enumerate() {
                let begin = end;
                end = begin + unit.len() + 1;
                if begin < start + found.len() && start < end - 1 {
                    places.push(u32::try_from(at + offset).unwrap_or(NOWHERE));
                }
            }
        }
    }
    if places.is_empty() {
        places.push(NOWHERE);
    }
    places
}

/// What must not hide in a part of the text that nobody has seen before.
fn asks(what: &What) -> bool {
    matches!(
        what,
        What::Question
            | What::Request
            | What::Demand
            | What::Notable
            | What::Withdrawn
            | What::Loss(_)
            | What::Deadline(_)
    )
}

fn unit(text: &str) -> Unit {
    let words = if is_label(text) {
        0
    } else {
        let words = text.split_whitespace();
        let bits = words.fold(0_u64, |bits, word| bits | 1 << (digest(word) % u64::BITS));
        bits.max(1)
    };
    Unit(digest(text), words)
}

fn digest(text: &str) -> u32 {
    let hash = Sha256::digest(text.as_bytes());
    hash.iter()
        .take(4)
        .fold(0, |sum, byte| (sum << 8) | u32::from(*byte))
}
