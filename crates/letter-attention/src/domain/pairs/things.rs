//! What a notice is about, as one name that its end repeats.
//!
//! The name decides which trouble an end ends, so it is rather too long than
//! too short: "web-1 http" and "web-1 ssh" are two things.

use std::sync::LazyLock;

use letter_core::MessageContent;

use super::{sentence::Said, words::StateWords};
use crate::{
    domain::{
        demand::{Span, Text, Zone},
        expression::Expression,
        pairs::is_in_subject,
    },
    model::{
        incident::Topic,
        parties::{ObjectKind, OwnObject},
    },
};

mod names;
mod title;

use names::Names;

/// A name longer than this is a sentence.
const LONGEST: usize = 120;
/// "Service: HTTP", one line of a report.
static LABEL: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(r"(?im)^\s*(?:service|check|component|сервис|служба|сервіс|служба|služba)\s*:[ \t]*(\S[^\n\r]{0,60})$")
        .expect("constant pattern")
});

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
            _ if is_label => self.of_check(&near, is_in_title, &sentences)?,
            Topic::Outage => self.of_outage(&near, is_in_title, &sentences, saying)?,
            Topic::Check => self.of_check(&near, is_in_title, &sentences)?,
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

    /// Whether the whole mail names nothing at all.
    pub fn are_none(&self, topic: Topic) -> bool {
        self.title().is_empty() && self.in_text(topic).is_empty()
    }

    fn in_text(&self, topic: Topic) -> Names<'_> {
        let mut far = Names::new(self, topic);
        for (_, piece) in self
            .zones
            .iter()
            .filter(|zone| zone.is_new_text())
            .flat_map(|zone| &zone.pieces)
        {
            far.read(piece);
        }
        far
    }

    /// The address or host beside the state, else the only one in the text.
    fn named(&self, near: &Names, topic: Topic) -> Option<String> {
        let far = self.in_text(topic);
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

    fn of_outage(
        &self,
        near: &Names,
        is_in_title: bool,
        sentences: &[&str],
        saying: &[&Said],
    ) -> Option<String> {
        let name = if near.is_empty() {
            // "Monitor is DOWN: My shop"
            match self.title() {
                title if title.is_empty() => self.named(near, Topic::Outage)?,
                title => return Some(title),
            }
        } else {
            self.named(near, Topic::Outage)?
        };
        // "Mail on web-1 is up" must not end "Shop on web-1 is down".
        let mut parts = if is_in_title {
            self.beside(&name, saying)
        } else {
            let mut parts = self.parts(&self.content.subject);
            parts.extend(self.parts_in(sentences, &name));
            parts
        };
        parts.extend(self.label());
        // "web-1:22" is a name of its own.
        let port = parts.iter().find(|part| {
            let rest = part.strip_prefix(name.as_str());
            rest.is_some_and(|rest| rest.starts_with(':'))
        });
        let name = port.cloned().unwrap_or(name);
        parts.retain(|part| !name.contains(part.as_str()));
        parts.sort();
        parts.dedup();
        Some(joined(std::iter::once(name).chain(parts)))
    }

    /// Builds and backups have names of any form, so everything in the subject
    /// that says something counts.
    fn of_check(&self, near: &Names, is_in_title: bool, sentences: &[&str]) -> Option<String> {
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
        if !is_in_title {
            let mut parts = self.parts_in(sentences, &name);
            parts.retain(|part| !name.contains(part.as_str()));
            name = joined(std::iter::once(name).chain(parts));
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

    /// What the sentences say is checked: "HTTP", "Shop on web-1".
    fn parts_in(&self, sentences: &[&str], name: &str) -> Vec<String> {
        let of = |sentence: &&str| {
            let mut parts = self.parts(sentence);
            parts.extend(self.guests(sentence, name));
            parts
        };
        let mut parts: Vec<String> = sentences.iter().flat_map(of).collect();
        parts.sort();
        parts.dedup();
        parts
    }

    fn parts(&self, text: &str) -> Vec<String> {
        let mut read = Text::default();
        read.push(text, 0, StateWords::lexicon());
        let found = self
            .words
            .all(&self.words.part, &read, 0..read.tokens().len());
        let named = |span: Span| {
            let part = read.word(span.first)?;
            // "port 22", "disk 3"
            let number = read.word(span.last + 1);
            let number = number.filter(|next| title::is_short_number(next));
            Some(match number {
                Some(number) => format!("{part} {number}"),
                None => part.to_owned(),
            })
        };
        found.into_iter().filter_map(named).collect()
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
