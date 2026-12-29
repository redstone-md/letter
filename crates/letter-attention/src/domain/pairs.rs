//! Which state a notice reports, and of what: attack and back to normal, down
//! and up, failed and passed.
//!
//! The two mistakes are not equal. A missed end leads to one needless case; an
//! end that is none hides a trouble that goes on. So an end has to be said as a
//! fact, and a mail that says two things says nothing.

use letter_core::{MessageContent, SourceRange};

mod sentence;
mod things;
mod words;

use self::{
    sentence::{Said, Sentences},
    things::Things,
    words::StateWords,
};
use super::{
    demand::{Text, Zone},
    mask::within,
};
use crate::model::{
    incident::{ServiceState, StateNotice, Topic},
    parties::OwnObject,
};

/// What a mail says about the state of something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StateReading {
    /// Nothing.
    None,
    /// Something, but not one state of one thing. Such a mail can neither be
    /// watched nor be quiet (specification 5.5, item 7).
    Unclear,
    Notice(StateNotice),
}

impl StateReading {
    pub fn notice(self) -> Option<StateNotice> {
        match self {
            Self::Notice(notice) => Some(notice),
            Self::None | Self::Unclear => None,
        }
    }
}

/// Reads the subject and what the sender wrote now, in every alternative.
/// `sender` is the registrable domain of the sender, which names nobody's
/// server.
pub(crate) fn read(
    content: &MessageContent,
    sender: Option<&str>,
    objects: &[OwnObject],
) -> StateReading {
    let words = StateWords::shared();
    let zones = Zone::all(content, StateWords::lexicon());
    // On a text of its own: a text knows the words of one lexicon only.
    let mut beginning = Text::default();
    beginning.push(within(&content.subject, 100), 0, StateWords::lexicon());
    if StateWords::lexicon().is_reply(&beginning) {
        // A person who writes about a notice reports no state.
        return StateReading::None;
    }
    let mut subject = Sentences::default();
    let mut body = Sentences::default();
    for zone in &zones {
        if zone.is_subject() {
            subject.read(zone, words);
        } else if zone.is_new_text() {
            body.read(zone, words);
        }
    }
    let is_silent = subject.said.is_empty() && body.said.is_empty();
    let is_doubtful = subject.is_doubtful || body.is_doubtful;
    if is_silent {
        return if is_doubtful {
            StateReading::Unclear
        } else {
            StateReading::None
        };
    }
    let notice = (!is_doubtful)
        .then(|| state_of(&subject, &body))
        .flatten()
        .and_then(|state| {
            let saying = said_in(&subject, &body, state);
            let is_label = is_only_label(&saying);
            let topic = topic_of(&saying, is_label, &zones, words)?;
            let things = Things {
                content,
                zones: &zones,
                sender,
                objects,
                words,
            };
            let object = things.object(topic, !subject.said.is_empty(), is_label, &saying);
            let Some(object) = object else {
                // "Build 2000 passed" ends nothing that anybody could wait for.
                let is_good_news = topic == Topic::Check
                    && state == ServiceState::Normal
                    && things.are_none(topic);
                return is_good_news.then_some(StateReading::None);
            };
            Some(StateReading::Notice(StateNotice {
                topic,
                state,
                object,
                source: saying.first()?.source,
            }))
        });
    notice.unwrap_or(StateReading::Unclear)
}

/// The one state that subject and text agree on.
fn state_of(subject: &Sentences, body: &Sentences) -> Option<ServiceState> {
    let Some(state) = subject.state() else {
        return if subject.said.is_empty() {
            body.state()
        } else {
            None
        };
    };
    let is_agreed = body.said.is_empty() || body.state() == Some(state);
    // "The attack is over": the text tells once more how it began.
    let is_recap = state == ServiceState::Normal && body.ends_well();
    (is_agreed || is_recap).then_some(state)
}

fn said_in<'a>(subject: &'a Sentences, body: &'a Sentences, state: ServiceState) -> Vec<&'a Said> {
    let all = subject.said.iter().chain(&body.said);
    all.filter(|said| said.state == state).collect()
}

/// "Back to normal" fits every trouble; what else the mail speaks of tells
/// which one it was.
fn topic_of(saying: &[&Said], is_label: bool, zones: &[Zone], words: &StateWords) -> Option<Topic> {
    let about = |is_wanted: &dyn Fn(&Zone) -> bool| {
        words.topic_among(
            zones
                .iter()
                .filter(|zone| is_wanted(zone))
                .map(|zone| &zone.text),
        )
    };
    if is_label {
        // The text of an alert and of its end differ, the title is the same.
        return about(&|zone| zone.is_subject())
            .or_else(|| saying.iter().filter_map(|said| said.topic).min())
            .or(Some(Topic::Check));
    }
    let from_subject = saying.iter().filter(|said| is_in_subject(said.source));
    let stated = from_subject
        .filter_map(|said| said.topic)
        .min()
        .or_else(|| saying.iter().filter_map(|said| said.topic).min());
    stated
        .or_else(|| about(&|zone| zone.is_subject()))
        .or_else(|| about(&|zone| zone.is_new_text()))
}

/// Whether the title itself reports nothing: "[FIRING] High load on web-1".
fn is_only_label(saying: &[&Said]) -> bool {
    let mut subject = saying
        .iter()
        .filter(|said| is_in_subject(said.source))
        .peekable();
    subject.peek().is_some() && subject.all(|said| said.is_label)
}

fn is_in_subject(source: SourceRange) -> bool {
    source.part == letter_core::TextPart::Subject
}
