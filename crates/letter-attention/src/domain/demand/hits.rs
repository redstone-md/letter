//! The losses, demands and requests of one text, after the refusals.

use super::{
    lexicon::{Lexicon, Topic},
    tokens::{Span, Text},
};
use crate::model::finding::Loss;

const LOSSES: [(Topic, Loss); 7] = [
    (Topic::Suspended, Loss::Suspended),
    (Topic::Closed, Loss::Closed),
    (Topic::Expires, Loss::Expires),
    (Topic::Abuse, Loss::Abuse),
    (Topic::Legal, Loss::Legal),
    (Topic::Overdue, Loss::Overdue),
    (Topic::PaymentFailed, Loss::PaymentFailed),
];
/// How many words around a loss are asked what it is about.
const REACH: usize = 14;
/// How far before a "not" the words "so that" may stand.
const PURPOSE: usize = 6;
/// How far before a thing "because of" may stand.
const CAUSE: usize = 3;

/// What the words of one text say, before it is known what counts.
pub struct Hits<'a> {
    pub lexicon: &'a Lexicon,
    pub text: &'a Text,
    pub losses: Vec<(Loss, Span)>,
    pub demands: Vec<Span>,
    pub requests: Vec<Span>,
    /// "We answer within 24 hours."
    pub promises: Vec<Span>,
    /// Ends that are no loss: "the link expires in 24 hours".
    pub unrelated: Vec<Span>,
    denied: Vec<Span>,
}

/// What must not be taken for a loss or a demand.
struct Refusals {
    not_needed: Vec<Span>,
    /// Losses that are denied: "will not be suspended".
    denied: Vec<Span>,
    cores: Vec<Span>,
    /// For each word: a thing the reader has, something else, or neither.
    things: Vec<Option<Thing>>,
    disclaimers: Vec<bool>,
    /// "How to avoid a suspension: ten tips".
    advice: Vec<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Thing {
    Service,
    Other,
}

impl<'a> Hits<'a> {
    pub fn find(lexicon: &'a Lexicon, text: &'a Text) -> Self {
        let refusals = Refusals::find(lexicon, text);
        let mut losses = Vec::new();
        for (topic, loss) in LOSSES {
            let found = lexicon.find_accepted(topic, text, |span| {
                refusals.allows_loss(lexicon, text, loss, span)
            });
            losses.extend(found.into_iter().map(|span| (loss, span)));
        }
        let unrelated = refusals.cores.iter().copied();
        let unrelated = unrelated
            .filter(|core| refusals.is_about_other(lexicon, text, Loss::Expires, *core))
            .collect();
        let mut demands = lexicon.find_accepted(Topic::Demand, text, |span| {
            !refusals.is_disclaimer(text, span)
                && !refusals.not_needed.iter().any(|no| no.overlaps(span))
        });
        let offers = sentences_with(lexicon, Topic::Offer, text);
        let mut requests = lexicon.find_accepted(Topic::Request, text, |span| {
            let before = span.first.saturating_sub(1);
            let is_no = |index| {
                text.word(index)
                    .is_some_and(|word| lexicon.vocabulary.no.has(word))
            };
            // "Не могли бы вы" begins with a "not" that asks.
            let is_denied = !is_no(span.first) && (before..=span.last).any(is_no);
            let is_polite = refusals
                .not_needed
                .iter()
                .any(|no| no.first <= span.first && span.last <= no.last);
            // "На сайте" ends like an imperative.
            let is_thing =
                span.first == span.last && refusals.things[span.first] == Some(Thing::Service);
            !(is_denied
                || is_thing
                || is_polite
                || refusals.is_disclaimer(text, span)
                || offers.get(text.sentence_of(span)) == Some(&true))
        });
        let mut promises = lexicon.find(Topic::Promise, text);
        // "Our team will respond within" is a promise, "we need a reply
        // within" is not: whoever begins first is right.
        let is_promised = |ask: &Span| {
            promises
                .iter()
                .any(|promise| promise.first < ask.first && promise.overlaps(*ask))
        };
        demands.retain(|ask| !is_promised(ask));
        requests.retain(|ask| !is_promised(ask));
        promises.retain(|promise| {
            !demands
                .iter()
                .chain(&requests)
                .any(|ask| ask.overlaps(*promise))
        });
        Self {
            lexicon,
            text,
            losses,
            demands,
            requests,
            promises,
            unrelated,
            denied: refusals.denied,
        }
    }

    /// Whether the words are denied: "the ticket was not closed".
    pub fn is_denied(&self, span: Span) -> bool {
        self.denied.iter().any(|core| core.overlaps(span))
    }

    /// "Do not reply to this email": a "not" directly before the words.
    pub fn follows_a_no(&self, span: Span) -> bool {
        let words = &self.lexicon.vocabulary;
        let sentence = self.text.sentence(self.text.sentence_of(span));
        (span.first.saturating_sub(2).max(sentence.start)..span.first)
            .filter_map(|index| self.text.word(index))
            .any(|word| words.no.has(word))
    }
}

impl Refusals {
    fn find(lexicon: &Lexicon, text: &Text) -> Self {
        let mut things = vec![None; text.tokens().len()];
        for (topic, thing) in [
            (Topic::Other, Thing::Other),
            (Topic::Service, Thing::Service),
        ] {
            for span in lexicon.find(topic, text) {
                things[span.first..=span.last].fill(Some(thing));
            }
        }
        let (cores, denied) = Self::denials(lexicon, text);
        Self {
            not_needed: lexicon.find(Topic::NotNeeded, text),
            denied,
            cores,
            things,
            disclaimers: sentences_with(lexicon, Topic::Disclaimer, text),
            advice: sentences_with(lexicon, Topic::Advice, text),
        }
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
                .find_map(
                    |(index, word)| match (words.no.has(word), words.helper.has(word)) {
                        (true, _) => Some(Some(index)),
                        (false, true) => None,
                        (false, false) => Some(None),
                    },
                )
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

    fn is_disclaimer(&self, text: &Text, span: Span) -> bool {
        self.disclaimers
            .get(text.sentence_of(span))
            .copied()
            .unwrap_or(false)
    }

    fn allows_loss(&self, lexicon: &Lexicon, text: &Text, loss: Loss, span: Span) -> bool {
        if self.is_disclaimer(text, span) || self.not_needed.iter().any(|no| no.overlaps(span)) {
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
            Loss::Abuse | Loss::Legal | Loss::Overdue | Loss::PaymentFailed => true,
        }
    }

    /// "A sign-in attempt was blocked", "the offer expires".
    fn is_about_other(&self, lexicon: &Lexicon, text: &Text, loss: Loss, core: Span) -> bool {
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
            let points_into = (clause..nearest)
                .rev()
                .take(2)
                .filter_map(|index| text.word(index))
                .any(|word| lexicon.vocabulary.into.has(word));
            return thing == Thing::Other || (is_other && points_into);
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

/// For each sentence, whether the topic occurs in it.
fn sentences_with(lexicon: &Lexicon, topic: Topic, text: &Text) -> Vec<bool> {
    let mut found = vec![false; text.sentences()];
    for span in lexicon.find(topic, text) {
        if let Some(entry) = found.get_mut(text.sentence_of(span)) {
            *entry = true;
        }
    }
    found
}
