//! Whether a date belongs to a demand, or to a promise, a sale or nothing.

use crate::{
    domain::demand::{Hits, Span, Topic},
    model::finding::Loss,
};

/// How many sentences away a demand may stand from "until 5 January".
const NEAR: usize = 2;
/// How many words may stand between a request and its day.
const DIRECTLY: usize = 3;

/// What a date was accepted for.
#[derive(Debug, Clone, Copy)]
pub struct Anchor {
    words: Span,
    kind: Kind,
    /// Something ends on that day, so its beginning counts.
    pub is_ending: bool,
    /// It has happened: "the payment failed on 28 December".
    pub is_event: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Loss,
    Demand,
    Request,
    Promise,
}

pub struct Context<'a> {
    hits: &'a Hits<'a>,
    anchors: Vec<Anchor>,
    sales: Vec<usize>,
    /// Sentences about a parcel, a refund, a link that expires, or something
    /// that is shown without being a loss (`as_asked`).
    elsewhere: Vec<usize>,
}

impl<'a> Context<'a> {
    pub fn new(hits: &'a Hits<'a>) -> Self {
        let plain = |kind| {
            move |words: &Span| Anchor {
                words: *words,
                kind,
                is_ending: false,
                is_event: false,
            }
        };
        let losses = hits.losses.iter().map(|(loss, words)| Anchor {
            words: *words,
            kind: Kind::Loss,
            is_ending: matches!(loss, Loss::Suspended | Loss::Closed | Loss::Expires),
            is_event: *loss == Loss::PaymentFailed,
        });
        let anchors = losses
            .chain(hits.demands.iter().map(plain(Kind::Demand)))
            .chain(hits.requests.iter().map(plain(Kind::Request)))
            .chain(hits.promises.iter().map(plain(Kind::Promise)))
            .collect();
        let sentences = |topic| {
            let found = hits.lexicon.find(topic, hits.text).into_iter();
            found.map(|words| hits.text.sentence_of(words)).collect()
        };
        let mut elsewhere: Vec<usize> = sentences(Topic::Delivery);
        elsewhere.extend(sentences(Topic::AsAsked));
        let unrelated = hits.unrelated.iter();
        elsewhere.extend(unrelated.map(|words| hits.text.sentence_of(*words)));
        Self {
            hits,
            anchors,
            sales: sentences(Topic::Sale),
            elsewhere,
        }
    }

    /// The demand, request or loss that `date` belongs to.
    ///
    /// `is_plain`: no word says "by" or "within", so only its own sentence
    /// counts. `is_spoken`: "on Friday" next to a mere request is a meeting,
    /// not a deadline, unless it follows directly: "confirm it on Friday".
    pub fn anchor(&self, date: Span, is_plain: bool, is_spoken: bool) -> Option<Anchor> {
        let sentence = self.hits.text.sentence_of(date);
        let own = || self.in_sentence(sentence);
        let has_loss = own().any(|anchor| anchor.kind == Kind::Loss);
        if self.sales.contains(&sentence) && !has_loss {
            return None;
        }
        let before = own()
            .filter(|anchor| anchor.words.first <= date.first)
            .max_by_key(|anchor| (anchor.words.last, anchor.kind != Kind::Promise));
        let nearest = before.or_else(|| {
            own()
                .filter(|anchor| anchor.words.first > date.first)
                .min_by_key(|anchor| (anchor.words.first, anchor.kind == Kind::Promise))
        });
        if let Some(anchor) = nearest {
            let is_enough = match anchor.kind {
                Kind::Promise => false,
                Kind::Request => {
                    !is_spoken || date.first.saturating_sub(anchor.words.last) <= DIRECTLY
                }
                Kind::Demand | Kind::Loss => true,
            };
            return is_enough.then_some(*anchor);
        }
        if is_plain || self.elsewhere.contains(&sentence) {
            return None;
        }
        (1..=NEAR)
            .flat_map(|step| [sentence.checked_sub(step), sentence.checked_add(step)])
            .flatten()
            .flat_map(|near| self.in_sentence(near))
            .find(|anchor| anchor.kind != Kind::Promise)
            .map(|anchor| Anchor {
                is_ending: false,
                ..*anchor
            })
    }

    /// A date of a sale, a parcel or a promise.
    pub fn is_harmless(&self, date: Span) -> bool {
        let sentence = self.hits.text.sentence_of(date);
        self.sales.contains(&sentence)
            || self.elsewhere.contains(&sentence)
            || self
                .in_sentence(sentence)
                .any(|anchor| anchor.kind == Kind::Promise)
    }

    /// Whether a loss or a demand stands in the same sentence. A mere request
    /// does not count: "call us from 8:00 to 22:00".
    pub fn has_demand_beside(&self, date: Span) -> bool {
        self.in_sentence(self.hits.text.sentence_of(date))
            .any(|anchor| matches!(anchor.kind, Kind::Loss | Kind::Demand))
    }

    /// "Immediately" says something only about its own sentence.
    pub fn belongs_to_sentence(&self, words: Span) -> bool {
        self.anchor(words, true, false).is_some()
    }

    fn in_sentence(&self, index: usize) -> impl Iterator<Item = &Anchor> {
        self.anchors
            .iter()
            .filter(move |anchor| self.hits.text.sentence_of(anchor.words) == index)
    }
}
