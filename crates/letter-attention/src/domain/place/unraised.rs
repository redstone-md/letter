//! Steps 3 to 7: no case and no rule that asks for one.

use letter_core::{Gap, Place};

use super::{
    Decided, alert,
    context::{Context, fact},
    decisions,
    grouping::group,
    kind, newsletter,
};
use crate::{
    domain::{
        closing,
        habit::Manner,
        rules::{self, Hits},
    },
    model::{
        approval::GateAnswer,
        decision::{Act, Target},
        finding::What,
        reason::{Reason, ReasonValue, Rule},
        sender::{Relation, Standing},
    },
};

/// Step 3. A decision never speaks for mail Letter did not read completely.
pub(super) fn by_decision(context: &Context) -> Option<Decided> {
    let decision = context.decisions.lowering()?;
    let alike = context.seen_before.saturating_add(1);
    let reason = decisions::reason(Rule::Decision, decision, alike);
    let is_about_text = matches!(decision.content.target, Target::Text(_));
    match decision.content.act {
        // Whoever only ever sent jokes may need help one day.
        Act::StayVisible if !is_about_text && !context.facts.is_bulk && context.asks() => None,
        // Nobody can say that the new words of another language ask for nothing.
        Act::StayVisible if context.decisions.is_outgrown() && !context.is_understood => None,
        Act::StayVisible if context.decisions.is_outgrown() && newsletter::warns(context) => None,
        Act::Spam => Some(Decided::plain(Place::Spam, vec![reason])),
        // It was said about mail with the usual numbers and addresses.
        Act::StayVisible if context.unusual.is_some() => None,
        _ if context.has_gap() => None,
        _ => Some(Decided::plain(Place::Ordinary, vec![reason])),
    }
}

/// Step 4. What the gate let through; the reason names the decision behind it.
pub(super) fn quiet(context: &Context, gate: Option<&GateAnswer>) -> Option<Decided> {
    let decisions = &context.decisions;
    let alike = context.seen_before.saturating_add(1);
    let decision = match gate? {
        GateAnswer::Quiet(_) => decisions.text.as_ref()?,
        GateAnswer::QuietBulk => &decisions.bulk.as_ref()?.decision,
        GateAnswer::WouldBeQuiet(_) | GateAnswer::Refused(_) => return None,
    };
    let mut reasons = vec![decisions::reason(Rule::Decision, decision, alike)];
    if matches!(gate, Some(GateAnswer::QuietBulk)) {
        reasons.push(fact(Rule::Ordinary, ReasonValue::Newsletter));
        if context.is_first_mail {
            // The journal names every new sender that was quiet at once.
            reasons.push(fact(Rule::Sender, ReasonValue::FirstMail));
        }
    }
    Some(Decided::plain(Place::Quiet, reasons))
}

/// Step 5. The filter alone sets nobody aside.
pub(super) fn spam(context: &Context) -> Option<Decided> {
    let says_spam = context.evidence.spam.is_spam || context.is_in_spam_folder();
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

/// Step 6. The caller made sure that no rule fired.
pub(super) fn ordinary(context: &Context) -> Option<Decided> {
    if context.has_gap() || context.decisions.changed || context.is_contradicted() {
        return None;
    }
    let facts = context.facts;
    // Threats and faults that the mail takes back stay in sight all the same.
    let takes_back = context.counted().any(|found| found.what == What::Withdrawn);
    if takes_back && !context.decisions.is_usual {
        return None;
    }
    // The rules that found nothing do not know the words of other languages.
    let is_understood = context.is_understood;
    if rules::is_cancelled(context) {
        let reason = fact(Rule::Invitation, ReasonValue::InvitationCancelled);
        return Some(Decided {
            alert: Some(alert::for_invitation(context)),
            ..Decided::plain(Place::Ordinary, vec![reason])
        });
    }
    if context.unusual.is_some() {
        return None;
    }
    if context.reports_an_end() {
        let known = fact(Rule::Ordinary, ReasonValue::KnownOrganisation);
        let asks_nothing = fact(Rule::Ordinary, ReasonValue::AsksNothing);
        return Some(Decided::plain(Place::Ordinary, vec![known, asks_nothing]));
    }
    if let Some(sent_at) = facts.answers {
        // R1: an answer that asks for nothing is ordinary mail.
        let mut reasons = vec![fact(Rule::Ordinary, ReasonValue::AnswerTo(sent_at))];
        if context.is_worded_receipt() {
            let receipt = fact(Rule::Ordinary, ReasonValue::AutomaticAnswer);
            reasons.insert(0, receipt);
            return Some(Decided::plain(Place::Ordinary, reasons));
        }
        if !is_understood {
            return None;
        }
        return Some(Decided {
            alert: Some(alert::for_digest(context)),
            ..Decided::plain(Place::Ordinary, reasons)
        });
    }
    if !is_understood || !context.is_proven() {
        return None;
    }
    let asks_nothing = fact(Rule::Ordinary, ReasonValue::AsksNothing);
    // One mail to "billing@" is no acquaintance with whoever writes from there.
    let written = match facts.sender.relation {
        Relation::KnownPerson { times_written } if !context.is_desk() => Some(times_written),
        _ => None,
    };
    let first = if let Some(times) = written {
        ReasonValue::TimesWritten(times)
    } else if newsletter::needs_no_look(context) {
        ReasonValue::Newsletter
    } else if context.is_known()
        // What a service writes for the first time may be the warning that no
        // list has the words for.
        && (context.seen_before > 0
            || context.is_usual_text()
            || context.is_mere_receipt()
            || closing::is_said(facts))
        && !context.matters()
        && context.manner != Manner::Surprising
        && !context.asks_for_a_look()
        && !newsletter::is_one(context)
    {
        ReasonValue::KnownOrganisation
    } else {
        return None;
    };
    let reasons = vec![fact(Rule::Ordinary, first), asks_nothing];
    Some(Decided::plain(Place::Ordinary, reasons))
}

/// Step 7, and everything a rule raised without being sure of it.
pub(super) fn unclear(context: &Context, hits: &Hits) -> Decided {
    let mut reasons = hits.reasons();
    if hits.has_urgent_bulk {
        reasons.push(fact(Rule::NotUnderstood, ReasonValue::UrgentBulk));
    }
    for doubt in doubts(context) {
        // R4 said it already.
        if !reasons.iter().any(|reason| reason.value == doubt.value) {
            reasons.push(doubt);
        }
    }
    if context.decisions.changed
        && !reasons
            .iter()
            .any(|reason| reason.value == ReasonValue::ChangedText)
    {
        reasons.push(fact(Rule::Decision, ReasonValue::ChangedText));
    }
    if context.is_first_mail {
        reasons.push(fact(Rule::Sender, ReasonValue::FirstMail));
    }
    if hits.raised.is_empty() {
        reasons.extend(not_understood(context));
    }
    if let Some((rule, source)) = context.unusual {
        reasons.push(context.pointed_out(rule, source));
    }
    if reasons.is_empty() {
        let value = match context.seen_before {
            0 => ReasonValue::NeverSentBefore,
            seen => ReasonValue::Undecided {
                times: seen.saturating_add(1),
            },
        };
        reasons.push(fact(Rule::NotUnderstood, value));
    }
    Decided {
        alert: alert::for_unclear(context, hits),
        group: group(context, hits),
        ..Decided::plain(Place::Unclear, reasons)
    }
}

/// What is missing about the sender. A confirmed one is not praised.
fn doubts(context: &Context) -> Vec<Reason> {
    let sender = &context.facts.sender;
    let mut doubts = Vec::new();
    match sender.standing {
        Standing::Proven => {}
        Standing::NotConfirmed => {
            doubts.push(fact(Rule::Sender, ReasonValue::SenderNotConfirmed));
        }
        Standing::Contradicted => {
            doubts.push(fact(Rule::Sender, ReasonValue::SenderContradicted));
        }
    }
    if sender.standing != Standing::Proven && context.evidence.receiver.has_no_results {
        doubts.push(fact(Rule::Sender, ReasonValue::NoSenderCheck));
    }
    if sender.is_forwarded_by_me {
        doubts.push(fact(Rule::Sender, ReasonValue::ForwardedByYou));
    }
    doubts
}

fn not_understood(context: &Context) -> Vec<Reason> {
    let mut reasons = Vec::new();
    for gap in &context.facts.gaps {
        let value = ReasonValue::NotRead(gap.clone());
        reasons.push(fact(Rule::NotUnderstood, value));
    }
    if let Some(question) = context.question() {
        let mut asks = fact(Rule::NotUnderstood, ReasonValue::AsksQuestion);
        asks.source = Some(question.source);
        reasons.push(asks);
    }
    if let Some(notable) = newsletter::notable(context) {
        reasons.push(context.quoted(Rule::NotUnderstood, notable.source));
    }
    let was_read = !context.facts.gaps.contains(&Gap::TextMissing);
    if context.facts.text.is_foreign && was_read {
        reasons.push(fact(Rule::NotUnderstood, ReasonValue::OtherLanguage));
    }
    reasons
}

/// Whether a one-time code stands in it.
pub(super) fn brings_code(context: &Context) -> bool {
    kind::has_one_time_code(&context.evidence.content)
}
