//! Whether a date belongs to a demand, or to a promise, a sale or nothing.

use crate::{
    domain::demand::{Hits, Span, Topic},
    model::finding::Loss,
};

/// How many sentences away a demand may stand from "until 5 January".
const NEAR: usize = 2;
/// How many words may stand between a request and its day.
const DIRECTLY: usize = 3;

/// How far apart "takes effect" and its day may stand.
const BESIDE: usize = 3;

/// What a date was accepted for.
#[derive(Debug, Clone, Copy)]
pub struct Anchor {
    pub words: Span,
    kind: Kind,
    /// Something ends on that day, so its beginning counts.
    pub is_ending: bool,
    /// It has happened: "the payment failed on 28 December".
    pub is_event: bool,
    /// The sender ends something of his: "free plans are being retired".
    pub is_closing: bool,
    /// Something of the reader runs out: "the certificate expires".
    pub is_expiry: bool,
    /// Nobody has to do it, and nothing is lost: "please review".
    pub is_request: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Loss,
    Demand,
    Request,
    Promise,
}

/// How a date is written, which decides how far it may stand from its demand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Manner {
    /// "By Friday", "within 24 hours".
    Bound,
    /// "In a day": also how long something takes. In another sentence than the
    /// demand it counts only for a loss.
    Loose,
    /// No word says "by", so only its own sentence counts.
    Plain,
    /// "On Friday" next to a mere request is a meeting, not a deadline, unless
    /// it follows directly: "confirm it on Friday".
    Spoken,
}

pub struct Context<'a> {
    hits: &'a Hits<'a>,
    anchors: Vec<Anchor>,
    sales: Vec<usize>,
    /// Sentences about a parcel, a refund, a link that expires, or something
    /// that is shown without being a loss (`as_asked`).
    elsewhere: Vec<usize>,
    /// "The flight on Friday has been cancelled."
    called_off: Vec<Span>,
}

impl<'a> Context<'a> {
    pub fn new(hits: &'a Hits<'a>) -> Self {
        let plain = |kind| {
            move |words: &Span| Anchor {
                words: *words,
                kind,
                is_ending: false,
                is_event: false,
                is_closing: false,
                is_expiry: false,
                is_request: kind == Kind::Request,
            }
        };
        let losses = hits.losses.iter().map(|(loss, words)| Anchor {
            words: *words,
            kind: Kind::Loss,
            is_ending: matches!(loss, Loss::Suspended | Loss::Closed | Loss::Expires),
            is_event: *loss == Loss::PaymentFailed,
            is_closing: *loss == Loss::Closed,
            is_expiry: *loss == Loss::Expires,
            is_request: false,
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
            called_off: hits.lexicon.find(Topic::CalledOff, hits.text),
        }
    }

    /// "In time" is no span of an hour, whatever "time" means in Danish.
    pub fn is_called_off(&self, date: Span) -> bool {
        self.called_off.iter().any(|event| event.overlaps(date))
    }

    pub fn is_within_called_off(&self, date: Span) -> bool {
        let holds = |event: &Span| event.first <= date.first && date.last <= event.last;
        self.called_off.iter().any(holds)
    }

    /// The demand, request or loss that `date` belongs to.
    pub fn anchor(&self, date: Span, manner: Manner) -> Option<Anchor> {
        let is_plain = matches!(manner, Manner::Plain | Manner::Spoken);
        if is_plain && self.is_called_off(date) {
            return None;
        }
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
                    manner != Manner::Spoken
                        || date.first.saturating_sub(anchor.words.last) <= DIRECTLY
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
            .find(|anchor| match manner {
                Manner::Loose => anchor.kind == Kind::Loss,
                _ => anchor.kind != Kind::Promise,
            })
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

    /// Whether a loss stands in the same sentence: "the server is off from 2:00
    /// to 5:00". A demand does not count: "come by Friday, open 8:00 to 13:00".
    pub fn has_loss_beside(&self, date: Span) -> bool {
        self.in_sentence(self.hits.text.sentence_of(date))
            .any(|anchor| anchor.kind == Kind::Loss)
    }

    /// Whether the reader is asked for something in the sentence.
    pub fn is_asked_beside(&self, date: Span) -> bool {
        self.in_sentence(self.hits.text.sentence_of(date))
            .any(|anchor| matches!(anchor.kind, Kind::Demand | Kind::Request))
    }

    /// "Our updated terms take effect on 7 January", in a text that threatens
    /// and demands nothing, speaks of no price and asks only for a look. The
    /// reader has nothing to do by then. "Sign it before the agreement takes
    /// effect" does ask for something.
    pub fn starts_terms(&self, date: Span) -> bool {
        let text = self.hits.text;
        let sentence = text.sentence_of(date);
        let vocabulary = &self.hits.lexicon.vocabulary;
        let is_near = |words: &Span| {
            let first = words.last.min(date.last);
            let second = words.first.max(date.first);
            text.sentence_of(*words) == sentence && second.saturating_sub(first) <= BESIDE
        };
        let starts = self.hits.lexicon.find(Topic::TakesEffect, text);
        let is_look = |request: &Span| {
            let mut words = (request.first..=request.last).filter_map(|at| text.word(at));
            words.any(|word| vocabulary.look.has(word))
        };
        starts.iter().any(is_near)
            && self.hits.losses.is_empty()
            && self.hits.demands.is_empty()
            && !self.hits.names_money
            && self.hits.requests.iter().all(is_look)
            && !text.words().any(|word| vocabulary.costs.has(word))
    }

    /// "Immediately" says something only about its own sentence, and nothing to
    /// a reader who knows that he signed in himself.
    pub fn belongs_to_sentence(&self, words: Span) -> bool {
        !(self.hits.is_plain_sign_in && self.is_if_not_you(words))
            && self.anchor(words, Manner::Plain).is_some()
    }

    /// "If you did not add this key, remove it immediately": nobody knows yet
    /// whether that is so, and no hour has passed.
    pub fn is_if_not_you(&self, words: Span) -> bool {
        let sentence = self.hits.text.sentence_of(words);
        self.hits.not_you.get(sentence) == Some(&true) && !self.has_loss_beside(words)
    }

    fn in_sentence(&self, index: usize) -> impl Iterator<Item = &Anchor> {
        self.anchors
            .iter()
            .filter(move |anchor| self.hits.text.sentence_of(anchor.words) == index)
    }
}
