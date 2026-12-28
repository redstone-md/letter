//! What a notice is about, as one name that its end repeats.
//!
//! The name decides which trouble an end ends, so it is rather too long than
//! too short: "web-1 http" and "web-1 ssh" are two things.

use std::sync::LazyLock;

use letter_core::MessageContent;
use regex::Regex;

use super::{sentence::Said, words::StateWords};
use crate::{
    domain::{
        demand::{Lexicon, Text, Zone},
        pairs::is_in_subject,
    },
    model::{
        incident::Topic,
        parties::{ObjectKind, OwnObject},
    },
};

mod names;

use names::{Names, trimmed};

/// A name longer than this is a sentence.
const LONGEST: usize = 120;
/// "Service: HTTP", one line of a report.
static LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?im)^\s*(?:service|check|component|сервис|служба|сервіс|служба|služba)\s*:[ \t]*(\S[^\n\r]{0,60})$")
        .expect("constant pattern")
});
/// Numbers and versions, which every notice has anew.
static NUMBER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:v?\d|[#№$€])").expect("constant pattern"));
static COMMIT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[0-9a-f]*\d[0-9a-f]*$").expect("constant pattern"));
static COUNT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([a-z]+):\d+$").expect("constant pattern"));
const SHORTEST_COMMIT: usize = 7;

pub struct Things<'a> {
    pub content: &'a MessageContent,
    pub zones: &'a [Zone<'a>],
    pub sender: Option<&'a str>,
    pub objects: &'a [OwnObject],
    pub words: &'a StateWords,
}

impl Things<'_> {
    /// `None` when the mail names nothing, or more than one thing.
    pub fn object(
        &self,
        topic: Topic,
        is_in_title: bool,
        is_label: bool,
        saying: &[&Said],
    ) -> Option<String> {
        let mut near = Names::new(self, topic);
        near.read(&self.content.subject);
        let sentences = self.sentences(saying);
        for sentence in &sentences {
            near.read(sentence);
        }
        let name = match topic {
            Topic::Attack => self.named(&near, topic)?,
            // The title tells what is wrong, and that is part of the name.
            _ if is_label => self.of_check(&near)?,
            Topic::Outage => self.of_outage(&near, is_in_title, &sentences)?,
            Topic::Check => self.of_check(&near)?,
        };
        let is_short = !name.is_empty() && name.len() <= LONGEST;
        is_short.then_some(name)
    }

    /// The sentences of the text that say it, each once.
    fn sentences(&self, saying: &[&Said]) -> Vec<&str> {
        let mut places: Vec<_> = saying.iter().map(|said| said.sentence).collect();
        places.dedup();
        places
            .into_iter()
            .filter(|place| !is_in_subject(*place))
            .filter_map(|place| {
                self.content
                    .text_of(place.part)?
                    .get(place.start..place.end)
            })
            .collect()
    }

    /// The address or host beside the state, else the only one in the text.
    fn named(&self, near: &Names, topic: Topic) -> Option<String> {
        let mut far = Names::new(self, topic);
        for (_, piece) in self
            .zones
            .iter()
            .filter(|zone| zone.is_new_text())
            .flat_map(|zone| &zone.pieces)
        {
            far.read(piece);
        }
        if near.is_empty() {
            return far.one();
        }
        // "web-1 is down", and three lines below: "web-2 as well".
        (!self.names_another(near, &far)).then(|| near.one())?
    }

    /// Whether the text names a further server of the user.
    fn names_another(&self, near: &Names, far: &Names) -> bool {
        [ObjectKind::Host, ObjectKind::Address]
            .into_iter()
            .any(|kind| {
                let mine = |names: &Names| -> Vec<String> {
                    let own = self.objects.iter().filter(|object| object.kind == kind);
                    own.map(|object| object.value.to_lowercase())
                        .filter(|value| names.has(value))
                        .collect()
                };
                let known = mine(near);
                !known.is_empty() && mine(far).iter().any(|name| !known.contains(name))
            })
    }

    fn of_outage(&self, near: &Names, is_in_title: bool, sentences: &[&str]) -> Option<String> {
        let name = if near.is_empty() {
            // "Monitor is DOWN: My shop"
            match self.title() {
                title if title.is_empty() => self.named(near, Topic::Outage)?,
                title => return Some(title),
            }
        } else {
            self.named(near, Topic::Outage)?
        };
        let mut parts = self.parts(&self.content.subject);
        if !is_in_title {
            parts.extend(sentences.iter().flat_map(|sentence| self.parts(sentence)));
        }
        if parts.is_empty() {
            parts.extend(self.label());
        }
        parts.retain(|part| !name.contains(part.as_str()));
        parts.sort();
        parts.dedup();
        Some(joined(std::iter::once(name).chain(parts)))
    }

    /// Builds and backups have names of any form, so everything in the subject
    /// that says something counts.
    fn of_check(&self, near: &Names) -> Option<String> {
        let mut name = self.title();
        if near.is_empty() {
            if name.is_empty() {
                name = self.named(near, Topic::Check)?;
            }
        } else {
            let thing = self.named(near, Topic::Check)?;
            if !near.are_in(&name) {
                name = joined([name, thing]);
            }
        }
        if let Some(label) = self.label().filter(|label| !name.contains(label.as_str())) {
            name = joined([name, label]);
        }
        Some(name)
    }

    fn label(&self) -> Option<String> {
        let part = self.content.alternatives.first()?;
        let found = LABEL.captures(crate::domain::mask::within(&part.text, 8 * 1024))?;
        Some(found[1].trim().to_lowercase())
    }

    fn parts(&self, text: &str) -> Vec<String> {
        let mut read = Text::default();
        read.push(text, 0);
        let found = self
            .words
            .all(&self.words.part, &read, 0..read.tokens().len());
        found
            .into_iter()
            .filter_map(|span| read.word(span.first).map(str::to_owned))
            .collect()
    }

    /// The words of the subject that name something.
    fn title(&self) -> String {
        let pieces = self.content.subject.split_whitespace();
        joined(pieces.filter_map(|piece| self.telling(piece)))
    }

    fn telling(&self, piece: &str) -> Option<String> {
        let inner = trimmed(piece).to_lowercase();
        // "[FIRING:2]"
        let inner = COUNT.replace(&inner, "$1").into_owned();
        if piece.starts_with('#') || inner.contains("://") || inner.contains('@') {
            return None;
        }
        if names::address(&inner).is_some() {
            return Some(inner);
        }
        let is_commit = inner.len() >= SHORTEST_COMMIT && COMMIT.is_match(&inner);
        if is_commit || NUMBER.is_match(&inner) {
            return None;
        }
        let mut read = Text::default();
        read.push(&inner, 0);
        let calendar = &Lexicon::shared().vocabulary;
        let says_nothing = (0..read.tokens().len()).all(|at| {
            let word = read.word(at).unwrap_or_default();
            !word.contains(char::is_alphanumeric)
                || self.words.at(&self.words.filler, &read, at).is_some()
                || calendar.months.iter().any(|month| month.has(word))
                || calendar.weekdays.iter().any(|day| day.has(word))
        });
        (!says_nothing).then_some(inner)
    }
}

fn joined(words: impl IntoIterator<Item = String>) -> String {
    let mut known: Vec<String> = Vec::new();
    for word in words {
        if known.len() > LONGEST {
            // Longer than any name already.
            break;
        }
        if !word.is_empty() && !known.contains(&word) {
            known.push(word);
        }
    }
    known.join(" ")
}
