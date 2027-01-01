//! The losses, demands and requests of one text, after the refusals.

use super::{
    lexicon::Lexicon,
    tokens::{Span, Text, Token},
    topic::Topic,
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
    /// The sentences that ask only a reader who did not do it himself.
    pub not_you: Vec<bool>,
    /// The notice of an ordinary sign-in: nothing says that it was a stranger,
    /// or that anything happened after it.
    pub is_plain_sign_in: bool,
    /// An amount stands somewhere in the mail.
    pub names_money: bool,
    denied: Vec<Span>,
}

/// How many words behind "renews itself" may still deny it.
const BEHIND: usize = 3;

impl<'a> Hits<'a> {
    /// `mine` are the names of the user's own servers and addresses.
    pub fn find(lexicon: &'a Lexicon, text: &'a Text, mine: &[Span], names_money: bool) -> Self {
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
                && !refusals.is_not_needed(text, span)
                && !is_denied(lexicon, text, span)
        });
        let mut offers = sentences_with(lexicon, Topic::Offer, text);
        // "Something missing? Write to us within 24 hours."
        for question in lexicon.find(Topic::MissingGoods, text) {
            if let Some(next) = offers.get_mut(text.sentence_of(question) + 1) {
                *next = true;
            }
        }
        let not_you = asked_if_not_you(lexicon, text);
        let mut requests = lexicon.find_accepted(Topic::Request, text, |span| {
            let before = span.first.saturating_sub(1);
            let is_no = |index| lexicon.denies(text, index);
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
                || tells_of_somebody(lexicon, text, span)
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
            is_plain_sign_in: !names_money && is_plain_sign_in(lexicon, text, &not_you),
            not_you,
            names_money,
            denied: refusals.denied,
        }
    }

    /// Whether the words are denied: "the ticket was not closed".
    pub fn is_denied(&self, span: Span) -> bool {
        self.denied.iter().any(|core| core.overlaps(span))
    }

    /// "Do not reply to this email": a "not" directly before the words.
    pub fn follows_a_no(&self, span: Span) -> bool {
        let sentence = self.text.sentence(self.text.sentence_of(span));
        (span.first.saturating_sub(2).max(sentence.start)..span.first)
            .any(|index| self.lexicon.denies(self.text, index))
    }
}

/// "If you do not recognise it, reset your password", the sentence behind "Not
/// you?", and "If not, reset it" behind "If this was you, all is well".
fn asked_if_not_you(lexicon: &Lexicon, text: &Text) -> Vec<bool> {
    let mut asked = sentences_with(lexicon, Topic::NotYou, text);
    for question in lexicon.find(Topic::NotYou, text) {
        let sentence = text.sentence_of(question);
        let last = text.sentence(sentence).next_back();
        if last.and_then(|at| text.word(at)) == Some("?")
            && let Some(next) = asked.get_mut(sentence + 1)
        {
            *next = true;
        }
    }
    let if_not = lexicon.find(Topic::IfNot, text);
    for was_you in lexicon.find(Topic::WasYou, text) {
        // "Was that you? Then ignore this mail. If not, change it."
        let after = text.sentence_of(was_you);
        for next in after + 1..asked.len().min(after + 3) {
            let begins = |word: &Span| word.first == text.sentence(next).start;
            asked[next] |= if_not.iter().any(begins);
        }
    }
    asked
}

/// "Suspicious", "someone else" and "your recovery address was changed" mean
/// more than a sign-in, unless they stand behind "if this was not you".
fn is_plain_sign_in(lexicon: &Lexicon, text: &Text, not_you: &[bool]) -> bool {
    let alarming = &lexicon.vocabulary.alarming;
    let mut said = text.tokens().iter().enumerate();
    let mut is_alarm = |(at, token): (usize, &Token)| {
        not_you.get(token.sentence) != Some(&true)
            && text.word(at).is_some_and(|word| alarming.has(word))
    };
    lexicon.has(Topic::SignIn, text) && !said.any(&mut is_alarm)
}

/// "Il pense à toi": whoever does it stands before the verb, so nobody is asked.
fn tells_of_somebody(lexicon: &Lexicon, text: &Text, request: Span) -> bool {
    let start = text.sentence(text.sentence_of(request)).start;
    let before = (start..request.first).next_back();
    before
        .and_then(|at| text.word(at))
        .is_some_and(|word| lexicon.vocabulary.subject.has(word))
}

/// "Not obligatory", "is not necessary": a "not" right before the demand, with
/// at most an "is" between them. "If not, it must be Monday" denies nothing, and
/// neither does "I can not" on the line before "we need somebody".
fn is_denied(lexicon: &Lexicon, text: &Text, demand: Span) -> bool {
    let start = text.sentence(text.sentence_of(demand)).start;
    let is_helper = |at: usize| {
        text.word(at)
            .is_some_and(|word| lexicon.vocabulary.helper.has(word))
    };
    let mut before = (start..demand.first).rev();
    let nearest = before.next();
    let beside = nearest.filter(|at| is_helper(*at)).and(before.next());
    let mut places = nearest.into_iter().chain(beside);
    places.any(|at| {
        let words = Span {
            first: at,
            last: demand.first,
        };
        lexicon.denies(text, at) && !text.has_break(words) && !follows_an_if(lexicon, text, at)
    })
}

fn follows_an_if(lexicon: &Lexicon, text: &Text, at: usize) -> bool {
    let conditions = lexicon.find(Topic::Condition, text);
    conditions.iter().any(|word| word.last + 1 == at)
}

/// "They expire next month, and auto-renew is on." An expiry is then no loss,
/// unless a "not" or an "if" says otherwise.
fn renews_itself(lexicon: &Lexicon, text: &Text) -> bool {
    lexicon.find(Topic::RenewsItself, text).iter().any(|words| {
        let sentence = text.sentence(text.sentence_of(*words));
        let before = sentence.start..words.first;
        // "Auto-renewal is not on", "läuft weiter ... nicht".
        let has_no = (sentence.start..sentence.end.min(words.last + 1 + BEHIND))
            .any(|index| lexicon.denies(text, index));
        let conditions = lexicon.find(Topic::Condition, text);
        !has_no && !conditions.iter().any(|word| before.contains(&word.first))
    })
}
