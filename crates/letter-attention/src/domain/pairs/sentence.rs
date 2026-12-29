//! What single sentences say about a state, and what takes it back.

use std::ops::Range;

use letter_core::SourceRange;

use super::words::StateWords;
use crate::{
    domain::demand::{Matcher, Span, Text, Zone},
    model::incident::{ServiceState, Topic},
};

mod label;

/// A denial reaches this many words.
const DENIAL_REACH: usize = 5;
/// More ends or asides in one sentence are no sentence. Those left out can only
/// keep a trouble in sight.
const MOST: usize = 50;

/// One state as one sentence says it.
#[derive(Debug, Clone, Copy)]
pub struct Said {
    /// `None` for words that fit every topic.
    pub topic: Option<Topic>,
    /// Only a word before the title says it: "[FIRING] ...".
    pub is_label: bool,
    pub state: ServiceState,
    pub source: SourceRange,
    /// The whole sentence.
    pub sentence: SourceRange,
}

/// What a subject or a text says, in its order.
#[derive(Debug, Default)]
pub struct Sentences {
    pub said: Vec<Said>,
    /// An end was denied: "the attack has not ended". That is no news of its
    /// own, but the mail is not silent either.
    pub is_doubtful: bool,
}

#[derive(Debug, Clone, Copy)]
struct Hit {
    topic: Option<Topic>,
    is_label: bool,
    state: ServiceState,
    span: Span,
}

impl Sentences {
    pub fn read(&mut self, zone: &Zone, words: &StateWords) {
        for index in 0..zone.text.sentences() {
            let reader = Reader::new(words, zone, zone.text.sentence(index));
            let is_label = zone.is_subject() && index == 0;
            let (hits, is_denied) = reader.hits(is_label);
            self.is_doubtful |= is_denied;
            let place = |bytes: Range<usize>| SourceRange {
                part: zone.part,
                start: bytes.start,
                end: bytes.end,
            };
            self.said.extend(hits.into_iter().map(|hit| Said {
                topic: hit.topic,
                is_label: hit.is_label,
                state: hit.state,
                source: place(zone.text.source(hit.span)),
                sentence: place(zone.text.source(Span {
                    first: reader.range.start,
                    last: reader.range.end - 1,
                })),
            }));
        }
    }

    /// The one state that is said.
    pub fn state(&self) -> Option<ServiceState> {
        let first = self.said.first()?.state;
        self.said
            .iter()
            .all(|said| said.state == first)
            .then_some(first)
    }

    /// Whatever was wrong is told first, and nothing goes wrong afterwards. In
    /// every alternative.
    pub fn ends_well(&self) -> bool {
        let mut parts: Vec<_> = self.said.iter().map(|said| said.source.part).collect();
        parts.dedup();
        parts.iter().all(|part| {
            let mut told = self.said.iter().filter(|said| said.source.part == *part);
            let is_normal = |said: &&Said| said.state == ServiceState::Normal;
            told.by_ref().any(|said| is_normal(&said)) && told.all(|said| is_normal(&said))
        })
    }
}

/// Looks at the words of one sentence.
struct Reader<'a> {
    words: &'a StateWords,
    text: &'a Text,
    /// The first piece of the zone, which is all of a subject.
    source: &'a str,
    range: Range<usize>,
    /// Where something begins that has not happened yet.
    condition: Option<usize>,
    /// The same for an end: "once it was filtered".
    waiting: Option<usize>,
    has_turn: bool,
}

impl<'a> Reader<'a> {
    fn new(words: &'a StateWords, zone: &'a Zone, range: Range<usize>) -> Self {
        let mut reader = Self {
            words,
            text: &zone.text,
            source: zone.pieces.first().map_or("", |(_, piece)| piece),
            range,
            condition: None,
            waiting: None,
            has_turn: false,
        };
        reader.condition = reader.first(&words.condition);
        let earlier = reader.first(&words.earlier);
        reader.waiting = [reader.condition, earlier].into_iter().flatten().min();
        reader.has_turn = !reader.find(&words.turn).is_empty();
        reader
    }

    /// The states that count, and whether an end was denied.
    fn hits(&self, is_label: bool) -> (Vec<Hit>, bool) {
        if self.range.is_empty() || self.text.word(self.range.end - 1) == Some("?") {
            return (Vec::new(), false);
        }
        let mut asides = self.find(&self.words.aside);
        asides.truncate(MOST);
        let mut troubles = Vec::new();
        let mut normals = Vec::new();
        let mut is_denied = false;
        let lookalikes = self.find(&self.words.no_end);
        let has_relapse = !self.find(&self.words.relapse).is_empty();
        for words in &self.words.topics {
            for span in self.find(&words.trouble) {
                let is_told = asides.iter().any(|aside| aside.overlaps(span));
                if !is_told && !self.is_condition(span) && !self.is_denied(span) {
                    troubles.push(hit(Some(words.topic), ServiceState::Trouble, span));
                }
            }
        }
        let topics = self.words.topics.iter();
        let ends = topics
            .map(|words| (Some(words.topic), &words.normal))
            .chain([(None, &self.words.common_normal)]);
        for (topic, list) in ends {
            for span in self.find(list) {
                let is_amount = self.is_amount(span.last);
                if is_amount || self.is_condition(span) || self.waits(span) {
                    continue;
                }
                let is_none = lookalikes.iter().any(|other| other.overlaps(span));
                if has_relapse || is_none || self.is_denied(span) || self.denies_inside(span) {
                    is_denied = true;
                } else {
                    normals.push(hit(topic, ServiceState::Normal, span));
                }
            }
        }
        normals.truncate(MOST);
        if is_label {
            self.label(&mut troubles, &mut normals);
        }
        // "The attack that started at 12:00 has ended", but not "ended and
        // started again".
        if !self.has_turn {
            troubles.retain(|trouble| {
                let ends = |normal: &Hit| {
                    normal.span.overlaps(trouble.span) && normal.span.last >= trouble.span.last
                };
                !normals.iter().any(ends)
            });
        }
        troubles.append(&mut normals);
        troubles.sort_by_key(|hit| hit.span.first);
        (troubles, is_denied)
    }

    fn find(&self, list: &Matcher) -> Vec<Span> {
        self.words.all(list, self.text, self.range.clone())
    }

    /// The first word of a list, except for "On 3 May the attack ended."
    fn first(&self, list: &Matcher) -> Option<usize> {
        let found = self.find(list).into_iter();
        found
            .filter(|word| !self.is_beside_number(*word))
            .map(|word| word.first)
            .min()
    }

    fn is_condition(&self, span: Span) -> bool {
        self.condition.is_some_and(|word| word < span.first)
    }

    fn waits(&self, span: Span) -> bool {
        self.waiting.is_some_and(|word| word <= span.last)
    }

    /// "The attack is over 12 Gbit/s."
    fn is_amount(&self, word: usize) -> bool {
        self.text.word(word) == Some("over") && self.is_number(word + 1)
    }

    fn is_number(&self, word: usize) -> bool {
        self.range.contains(&word)
            && self
                .text
                .word(word)
                .is_some_and(|word| word.starts_with(|sign: char| sign.is_ascii_digit()))
    }

    fn is_beside_number(&self, span: Span) -> bool {
        let before = span.first.checked_sub(1);
        before.is_some_and(|word| self.is_number(word)) || self.is_number(span.last + 1)
    }

    /// "No attack was detected", but not "no action is needed: web-1 is up".
    fn is_denied(&self, span: Span) -> bool {
        let mut start = span.first;
        while start > self.range.start && span.first - start < DENIAL_REACH {
            if matches!(self.text.word(start - 1), Some("," | ":" | "-")) {
                break;
            }
            start -= 1;
        }
        let before = start..span.first;
        [&self.words.denial, &self.words.absence]
            .iter()
            .any(|list| !self.words.all(list, self.text, before.clone()).is_empty())
    }

    fn denies_inside(&self, span: Span) -> bool {
        // "The attack on web-1 is almost over", "partially restored"
        let hedged = span.first.saturating_sub(2).max(self.range.start)..span.last + 1;
        let inside = span.first..span.last + 1;
        [(&self.words.denial, inside), (&self.words.nearly, hedged)]
            .into_iter()
            .any(|(list, range)| !self.words.all(list, self.text, range).is_empty())
    }
}

fn hit(topic: Option<Topic>, state: ServiceState, span: Span) -> Hit {
    Hit {
        topic,
        is_label: false,
        state,
        span,
    }
}
