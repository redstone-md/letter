//! The losses, demands and requests of one text, after the refusals.

use super::{
    lexicon::{Lexicon, Topic},
    tokens::{Span, Text},
};
use crate::model::finding::Loss;

mod refusals;

use refusals::{Refusals, Thing, sentences_with};

const LOSSES: [(Topic, Loss); 7] = [
    (Topic::Suspended, Loss::Suspended),
    (Topic::Closed, Loss::Closed),
    (Topic::Expires, Loss::Expires),
    (Topic::Abuse, Loss::Abuse),
    (Topic::Legal, Loss::Legal),
    (Topic::Overdue, Loss::Overdue),
    (Topic::PaymentFailed, Loss::PaymentFailed),
];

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
    /// Expiries that take care of themselves: no loss, still worth a look.
    pub settled: Vec<Span>,
    denied: Vec<Span>,
}

impl<'a> Hits<'a> {
    /// `mine` are the names of the user's own servers and addresses.
    pub fn find(lexicon: &'a Lexicon, text: &'a Text, mine: &[Span]) -> Self {
        let mut refusals = Refusals::find(lexicon, text);
        for object in mine {
            refusals.things[object.first..=object.last].fill(Some(Thing::Service));
        }
        let mut losses = Vec::new();
        for (topic, loss) in LOSSES {
            let found = lexicon.find_accepted(topic, text, |span| {
                refusals.allows_loss(lexicon, text, loss, span)
            });
            losses.extend(found.into_iter().map(|span| (loss, span)));
        }
        for span in refusals.locked(lexicon, text, mine) {
            if !losses.iter().any(|(_, known)| known.overlaps(span)) {
                losses.push((Loss::Suspended, span));
            }
        }
        let mut settled = Vec::new();
        let is_paid = !losses.iter().any(|(loss, _)| *loss == Loss::PaymentFailed);
        if is_paid && renews_itself(lexicon, text) {
            let is_expiry = |(loss, _): &mut (Loss, Span)| *loss == Loss::Expires;
            settled.extend(losses.extract_if(.., is_expiry).map(|(_, words)| words));
        }
        let unrelated = refusals.cores.iter().copied();
        let unrelated = unrelated
            .filter(|core| refusals.is_about_other(lexicon, text, Loss::Expires, *core))
            .collect();
        let mut demands = lexicon.find_accepted(Topic::Demand, text, |span| {
            !refusals.is_disclaimer(text, span)
                && !refusals.not_needed.iter().any(|no| no.overlaps(span))
        });
        let mut offers = sentences_with(lexicon, Topic::Offer, text);
        // "Something missing? Write to us within 24 hours."
        for question in lexicon.find(Topic::MissingGoods, text) {
            if let Some(next) = offers.get_mut(text.sentence_of(question) + 1) {
                *next = true;
            }
        }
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
            settled,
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

/// "They expire next month, and auto-renew is on." An expiry is then no loss,
/// unless a "not" or an "if" stands before the words.
fn renews_itself(lexicon: &Lexicon, text: &Text) -> bool {
    lexicon.find(Topic::RenewsItself, text).iter().any(|words| {
        let start = text.sentence(text.sentence_of(*words)).start;
        let before = start..words.first;
        let has_no = before
            .clone()
            .filter_map(|index| text.word(index))
            .any(|word| lexicon.vocabulary.no.has(word));
        let conditions = lexicon.find(Topic::Condition, text);
        !has_no && !conditions.iter().any(|word| before.contains(&word.first))
    })
}
