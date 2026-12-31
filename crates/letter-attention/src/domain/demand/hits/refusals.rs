//! Words that take a loss or a demand back.

use crate::{
    domain::demand::{
        lexicon::Lexicon,
        tokens::{Span, Text},
        topic::Topic,
    },
    model::finding::Loss,
};

/// How many words around a loss are asked what it is about.
const REACH: usize = 14;
/// How far before a "not" the words "so that" may stand.
const PURPOSE: usize = 6;
/// How far before a thing "because of" may stand.
const CAUSE: usize = 3;
/// How many words may stand between an own server and "null-routed".
const BESIDE: usize = 5;

/// What must not be taken for a loss or a demand.
pub(super) struct Refusals {
    pub(super) not_needed: Vec<Span>,
    /// Losses that are denied: "will not be suspended".
    pub(super) denied: Vec<Span>,
    pub(super) cores: Vec<Span>,
    /// For each word: a thing the reader has, something else, or neither.
    pub(super) things: Vec<Option<Thing>>,
    disclaimers: Vec<Span>,
    /// "How to avoid a suspension: ten tips".
    advice: Vec<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Thing {
    Service,
    Other,
}

impl Refusals {
    pub(super) fn find(lexicon: &Lexicon, text: &Text) -> Self {
        let mut things = vec![None; text.tokens().len()];
        for (topic, thing) in [
            (Topic::Other, Thing::Other),
            (Topic::Service, Thing::Service),
        ] {
            // "obchod.example" is a site and no shop.
            let is_site = |span: Span| text.word(span.first).is_some_and(|it| it.contains('.'));
            for span in lexicon.find(topic, text) {
                if thing == Thing::Other && (is_site(span) || is_in_name(lexicon, text, span)) {
                    continue;
                }
                // "The attack on the server" is an attack, and only what
                // follows it is a server.
                let is_aimed = |index: &usize| {
                    things[*index] == Some(Thing::Other)
                        && text
                            .word(index + 1)
                            .is_some_and(|word| lexicon.vocabulary.into.has(word))
                };
                let aimed = (span.first..span.last).rev().find(is_aimed);
                let first = aimed.map_or(span.first, |index| index + 1);
                things[first..=span.last].fill(Some(thing));
            }
        }
        let (cores, denied) = Self::denials(lexicon, text);
        let mut not_needed = lexicon.find(Topic::NotNeeded, text);
        not_needed.extend(lexicon.find(Topic::AsAsked, text));
        // "We have not lifted the suspension" takes nothing back.
        let is_no = |at: usize| lexicon.denies(text, at);
        not_needed.retain(|words| {
            let is_denied = !is_no(words.first) && words.first.checked_sub(1).is_some_and(is_no);
            !is_denied && !Self::is_of_two(lexicon, text, *words)
        });
        Self {
            not_needed,
            denied,
            cores,
            things,
            disclaimers: lexicon.find(Topic::Disclaimer, text),
            advice: sentences_with(lexicon, Topic::Advice, text),
        }
    }

    /// "We need somebody by Monday and I can not come": the "not" belongs to the
    /// next clause.
    fn is_of_two(lexicon: &Lexicon, text: &Text, words: Span) -> bool {
        let Some(no) = (words.first + 1..=words.last).find(|at| lexicon.denies(text, *at)) else {
            return false;
        };
        let before = Span { last: no, ..words };
        let joins = |at| lexicon.is_own(text, at, |words| &words.joining);
        text.has_break(before) || (words.first + 1..no).any(joins)
    }

    /// The words of a loss, and those of them with a "not" before them.
    fn denials(lexicon: &Lexicon, text: &Text) -> (Vec<Span>, Vec<Span>) {
        let cores = lexicon.find(Topic::Core, text);
        let words = &lexicon.vocabulary;
        let is_denied = |core: &Span| {
            let start = text.sentence(text.sentence_of(*core)).start;
            let no = (start..core.first)
                .rev()
                .map_while(|index| Some((index, text.word(index)?)))
                .find_map(|(index, word)| {
                    match (lexicon.denies(text, index), words.helper.has(word)) {
                        (true, _) => Some(Some(index)),
                        (false, true) => None,
                        (false, false) => Some(None),
                    }
                })
                .flatten();
            // "So that your services are not switched off" is a warning.
            let is_warning = |no: usize| {
                (no.saturating_sub(PURPOSE).max(start)..no)
                    .filter_map(|index| text.word(index))
                    .any(|word| words.purpose.has(word))
            };
            no.is_some_and(|no| !is_warning(no))
        };
        let denied = cores.iter().copied().filter(is_denied).collect();
        (cores, denied)
    }

    /// "We null-routed web-1": beside a name no other word has to say what is
    /// locked.
    pub(super) fn locked(&self, lexicon: &Lexicon, text: &Text, mine: &[Span]) -> Vec<Span> {
        let locked = lexicon.find(Topic::Locked, text).into_iter();
        let beside = locked.filter_map(|span| {
            let object = mine.iter().find(|object| {
                let gap = object.first.max(span.first) - object.last.min(span.last);
                gap <= BESIDE && text.sentence_of(**object) == text.sentence_of(span)
            })?;
            self.allows_loss(lexicon, text, Loss::Suspended, span)
                .then(|| Span {
                    first: object.first.min(span.first),
                    last: object.last.max(span.last),
                })
        });
        beside.collect()
    }

    /// Whether something is said not to be needed: "you do not have to be at
    /// home". The verb follows at once, with at most a "that" between them.
    /// "You need not call but must reply" still asks for a reply.
    pub(super) fn is_not_needed(&self, text: &Text, ask: Span) -> bool {
        self.not_needed.iter().any(|no| {
            let between = no.last + 1..ask.first;
            let follows = no.last < ask.first
                && between.len() < 2
                && text.sentence_of(*no) == text.sentence_of(ask)
                && !between.clone().any(|at| text.word(at) == Some(","));
            no.overlaps(ask) || follows
        })
    }

    pub(super) fn is_disclaimer(&self, text: &Text, span: Span) -> bool {
        let sentence = text.sentence_of(span);
        self.disclaimers.iter().any(|words| {
            let own = text.sentence_of(*words);
            // "Not the intended recipient? Tell us at once."
            let is_asked = || text.word(text.sentence(own).end - 1) == Some("?");
            own == sentence || (own + 1 == sentence && is_asked())
        })
    }

    /// "Your account will be suspended, this message is confidential": what
    /// stands before the set phrase, in a clause of its own, is meant.
    fn is_disclaimed(&self, text: &Text, loss: Loss, span: Span) -> bool {
        let may_stand_beside = !matches!(loss, Loss::Abuse | Loss::Legal | Loss::Fault);
        self.disclaimers.iter().any(|words| {
            let comma = |at| text.word(at) == Some(",");
            let is_apart = may_stand_beside && (span.last + 1..words.first).any(comma);
            text.sentence_of(*words) == text.sentence_of(span) && !is_apart
        })
    }

    pub(super) fn allows_loss(
        &self,
        lexicon: &Lexicon,
        text: &Text,
        loss: Loss,
        span: Span,
    ) -> bool {
        if self.is_disclaimed(text, loss, span)
            || self.not_needed.iter().any(|no| no.overlaps(span))
        {
            return false;
        }
        let core = self.cores.iter().rfind(|core| core.overlaps(span));
        if core.is_some_and(|core| self.denied.contains(core)) {
            return false;
        }
        match loss {
            Loss::Suspended | Loss::Closed | Loss::Expires => {
                let core = core.copied().unwrap_or(span);
                let is_advice = self.advice.get(text.sentence_of(span)) == Some(&true);
                !is_advice && !self.is_about_other(lexicon, text, loss, core)
            }
            Loss::Abuse | Loss::Legal | Loss::Overdue | Loss::PaymentFailed | Loss::Fault => true,
        }
    }

    /// "A sign-in attempt was blocked", "the offer expires".
    pub(super) fn is_about_other(
        &self,
        lexicon: &Lexicon,
        text: &Text,
        loss: Loss,
        core: Span,
    ) -> bool {
        let index = text.sentence_of(core);
        let sentence = text.sentence(index);
        let from = core.first.saturating_sub(REACH).max(sentence.start);
        let clause = (from..core.first)
            .rev()
            .find(|index| matches!(text.word(*index), Some("," | ":")))
            .map_or(from, |comma| comma + 1);
        let before = |from: usize| {
            (from..core.first)
                .rev()
                .find_map(|index| Some((index, self.things[index]?)))
        };
        if let Some((nearest, thing)) = before(clause).or_else(|| before(from)) {
            let subject = (clause..core.first).find_map(|index| Some((index, self.things[index]?)));
            // "Due to attacks from your server it was locked": the server was.
            let is_cause = |thing: usize| {
                (thing.saturating_sub(CAUSE).max(clause)..thing)
                    .filter_map(|index| text.word(index))
                    .any(|word| lexicon.vocabulary.cause.has(word))
            };
            let is_other =
                subject.is_some_and(|(index, thing)| thing == Thing::Other && !is_cause(index));
            // "The attack on your server web-1": the thing begins at "your".
            let begin = (clause..nearest)
                .rev()
                .take_while(|index| self.things[*index] == Some(Thing::Service))
                .last()
                .unwrap_or(nearest);
            let points_into = (begin.saturating_sub(2).max(clause)..nearest)
                .filter_map(|index| text.word(index))
                .any(|word| lexicon.vocabulary.into.has(word));
            return thing == Thing::Other || (is_other && points_into);
        }
        // "Your app was rejected": the words of the loss name their own thing.
        let named = (core.first..=core.last).find_map(|index| self.things[index]);
        if named == Some(Thing::Service) {
            return false;
        }
        let after =
            (core.last + 1..sentence.end.min(core.last + 5)).find_map(|index| self.things[index]);
        let earlier = || {
            let previous = text.sentence(index.checked_sub(1)?);
            previous.rev().find_map(|index| self.things[index])
        };
        match after {
            Some(thing) => thing == Thing::Other,
            None => loss == Loss::Expires && earlier() == Some(Thing::Other),
        }
    }
}

/// "Your project birch-shop": a shop in the name of a thing is no shop.
fn is_in_name(lexicon: &Lexicon, text: &Text, span: Span) -> bool {
    let is_tied = |index: usize| text.tokens().get(index).is_some_and(|word| word.is_tied);
    if !is_tied(span.first) && !is_tied(span.last + 1) {
        return false;
    }
    let first = (0..=span.first).rev().find(|index| !is_tied(*index));
    let thing = first
        .and_then(|first| first.checked_sub(1))
        .map(|index| Span {
            first: index,
            last: index,
        });
    thing.is_some_and(|thing| {
        lexicon
            .find(Topic::Service, text)
            .iter()
            .any(|it| it.last == thing.last)
    })
}

/// For each sentence, whether the topic occurs in it.
pub(super) fn sentences_with(lexicon: &Lexicon, topic: Topic, text: &Text) -> Vec<bool> {
    let mut found = vec![false; text.sentences()];
    for span in lexicon.find(topic, text) {
        if let Some(entry) = found.get_mut(text.sentence_of(span)) {
            *entry = true;
        }
    }
    found
}
