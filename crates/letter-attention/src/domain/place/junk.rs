//! What makes a mail spam: its signs, or what the trained filter says.

use std::cmp::Reverse;

use letter_core::Place;

use super::{
    Decided,
    context::{Context, fact},
    unraised::doubts,
};
use crate::{
    domain::spam::{has_other_than_words, is_plain_spam},
    model::{
        decision::Act,
        reason::{ReasonValue, Rule},
        spam::SpamSign,
    },
};

/// Before any rule raises: a stranger whose mail has the signs of spam. What it
/// asks, threatens or promises is a part of the bait, so it opens no case.
pub(super) fn by_signs(context: &Context) -> Option<Decided> {
    let facts = context.facts;
    if !is_plain_spam(facts) || is_vouched_for(context) {
        return None;
    }
    let mut signs = facts.spam_signs.clone();
    signs.sort_by_key(|sign| Reverse(sign.weight()));
    let words = &context.evidence.spam.words;
    let mut reasons: Vec<_> = signs
        .into_iter()
        .map(|sign| match sign {
            SpamSign::LikeSpam if !words.is_empty() => ReasonValue::SpamWords(words.clone()),
            sign => ReasonValue::SpamSign(sign),
        })
        .map(|value| fact(Rule::Spam, value))
        .collect();
    reasons.extend(doubts(context));
    if context.is_first_mail {
        reasons.push(fact(Rule::Spam, ReasonValue::FirstMail));
    }
    Some(Decided::plain(Place::Spam, reasons))
}

/// The user knows the sender, wrote to him, or decided something about him.
fn is_vouched_for(context: &Context) -> bool {
    let decisions = &context.decisions;
    context.is_known()
        || decisions.says(Act::NotSpam)
        || decisions.changed
        || decisions.lowering().is_some()
        || context.is_awaited
}

/// What the server says counts by itself. Words of earlier spam need a
/// sign beside them: honest mail about money and prizes has the same ones.
pub(super) fn by_words(context: &Context) -> Option<Decided> {
    let is_flagged = context.evidence.content.flagged_as_spam;
    let is_borne_out = is_flagged || has_other_than_words(&context.facts.spam_signs);
    let says_spam = (context.evidence.spam.is_spam && is_borne_out) || context.is_in_spam_folder();
    if !says_spam
        || context.is_known()
        || context.decisions.says(Act::NotSpam)
        || context.decisions.changed
        || context.facts.answers.is_some()
        || is_worth_reading(context)
    {
        return None;
    }
    let mut reasons = Vec::new();
    if !context.evidence.spam.words.is_empty() {
        let words = context.evidence.spam.words.clone();
        reasons.push(fact(Rule::Spam, ReasonValue::SpamWords(words)));
    }
    if context.is_in_spam_folder() {
        reasons.push(fact(Rule::Spam, ReasonValue::FoundInSpam));
    }
    reasons.extend(doubts(context));
    if context.is_first_mail || reasons.is_empty() {
        reasons.push(fact(Rule::Spam, ReasonValue::FirstMail));
    }
    Some(Decided::plain(Place::Spam, reasons))
}

/// Proven, not bulk, and it asks, names a date or is addressed to the user
/// personally. The folder of the provider is stricter: only a question counts
/// there (5.9).
pub(super) fn is_worth_reading(context: &Context) -> bool {
    let facts = context.facts;
    context.is_proven()
        && !facts.is_bulk
        && (context.question().is_some()
            || context.deadlines().next().is_some()
            || (facts.is_addressed_to_me && !context.is_in_spam_folder()))
}
