//! The raise rules R1 to R5 and R7 to R10.

use letter_core::{Gap, SectionKind};

use super::place::{
    context::{Context, fact},
    newsletter,
};
use crate::model::{
    finding::{Loss, What},
    parties::Party,
    reason::{ReasonValue, Rule},
    sender::Relation,
};

mod hits;
mod invitation;
mod returned;

pub(crate) use hits::{Hits, Lift};
pub(crate) use invitation::{choose as choose_appointment, is_cancelled};

/// Runs every rule. They do not know of each other, except that own objects
/// count only beside a demand, a date or a new text.
pub(crate) fn raise(context: &Context) -> Hits {
    let mut hits = Hits::default();
    loss_and_date(context, &mut hits);
    my_thread(context, &mut hits);
    known_person(context, &mut hits);
    new_text(context, &mut hits);
    my_mail_failed(context, &mut hits);
    pins(context, &mut hits);
    invitation::raise(context, &mut hits);
    not_read_here(context, &mut hits);
    if context.lets_loss_pass() {
        hits.raised.retain(|hit| hit.reason.rule != Rule::Loss);
    }
    if context.decisions.refuses_case() {
        // "Just an advert" was said about the words, not about whoever may
        // send them next with another number. It stays in sight.
        for hit in &mut hits.raised {
            hit.lift = Lift::Unclear;
        }
    }
    hits
}

/// R2 and R3.
fn loss_and_date(context: &Context, hits: &mut Hits) {
    let losses: Vec<_> = context.losses().map(|(_, finding)| finding).collect();
    let dates: Vec<_> = context.deadlines().collect();
    if losses.is_empty() && dates.is_empty() {
        return;
    }
    let speaks_of_mine = !context.own_objects().is_empty()
        || (!losses.is_empty()
            && context
                .counted()
                .any(|finding| finding.what == What::ExistingService));
    if context.facts.is_bulk && !speaks_of_mine && !context.matters() {
        let has_both = !losses.is_empty() && !dates.is_empty();
        let is_enough = if context.is_known() && newsletter::is_one(context) {
            // News about a court or a closed bridge concerns nobody's account.
            has_both && newsletter::ends_something(context)
        } else if newsletter::is_news(context.facts, context.manner) {
            // An offer ends as well, and every newsletter names days.
            newsletter::ends_something(context)
                || context.losses().any(|(loss, _)| loss != Loss::Expires)
        } else {
            has_both || context.is_known()
        };
        if !is_enough {
            hits.has_uncounted_words = true;
            hits.has_urgent_bulk = !context.repeats_itself();
            return;
        }
    }
    let is_sure = context.is_sure() && !context.is_set_aside();
    for finding in losses {
        hits.add(context.quoted(Rule::Loss, finding.source), is_sure);
    }
    for (_, finding) in dates {
        hits.add(
            context.quoted(Rule::DateAndRequest, finding.source),
            is_sure,
        );
    }
}

/// R1. An answer without a question is not raised here; it is ordinary mail.
fn my_thread(context: &Context, hits: &mut Hits) {
    if context.is_worded_receipt() || context.facts.failure.is_some() {
        return;
    }
    let is_needed = !context.is_contradicted();
    if context.is_awaited {
        hits.add(fact(Rule::MyThread, ReasonValue::AwaitedAnswer), is_needed);
    }
    let Some(sent_at) = context.facts.answers else {
        return;
    };
    if let Some(question) = context.question() {
        hits.add(
            fact(Rule::MyThread, ReasonValue::AnswerTo(sent_at)),
            is_needed,
        );
        let mut asks = fact(Rule::MyThread, ReasonValue::AsksQuestion);
        asks.source = Some(question.source);
        hits.add(asks, is_needed);
    }
}

/// R4.
fn known_person(context: &Context, hits: &mut Hits) {
    let Relation::KnownPerson { times_written } = context.facts.sender.relation else {
        return;
    };
    if context.is_mere_receipt() && context.facts.answers.is_some() {
        return;
    }
    if !context.is_proven() {
        let doubt = if context.is_contradicted() {
            ReasonValue::SenderContradicted
        } else {
            ReasonValue::SenderNotConfirmed
        };
        hits.add(fact(Rule::KnownPerson, doubt), false);
    } else if let Some(question) = context.question().filter(|_| !context.is_mere_receipt()) {
        let mut asks = fact(Rule::KnownPerson, ReasonValue::AsksQuestion);
        asks.source = Some(question.source);
        hits.add(asks, true);
        let written = ReasonValue::TimesWritten(times_written);
        hits.add(fact(Rule::KnownPerson, written), true);
    }
}

/// R5. It speaks on every arrival until the user has decided.
fn new_text(context: &Context, hits: &mut Hits) {
    // A service that passes on the words of people is no person.
    let is_person =
        context.is_known_person() || matches!(context.facts.sender.party, Party::Person(_));
    let is_decided = context
        .decisions
        .is_decided(is_person && !context.is_desk(), context.is_important());
    let is_receipt = context.facts.answers.is_some() && context.is_worded_receipt();
    if !context.matters() || is_decided || is_receipt || context.reports_an_end() {
        return;
    }
    let value = match context.seen_before {
        _ if context.decisions.changed => ReasonValue::ChangedText,
        0 => ReasonValue::NeverSentBefore,
        seen => ReasonValue::Undecided {
            times: seen.saturating_add(1),
        },
    };
    hits.add(fact(Rule::NewText, value), false);
}

/// R7.
fn my_mail_failed(context: &Context, hits: &mut Hits) {
    if let Some((failure, is_mine)) = &context.facts.failure {
        // Anybody can send a report, with any words in it.
        let answer = if context.is_proven() && !failure.explanation.is_empty() {
            failure.explanation.clone()
        } else {
            returned::summary(failure)
        };
        let reason = fact(Rule::MyMailFailed, ReasonValue::NotDelivered(answer));
        let is_needed = (*is_mine && !context.is_contradicted()) || context.is_sure();
        hits.add(reason, is_needed);
    }
}

/// R8.
fn pins(context: &Context, hits: &mut Hits) {
    if let Some(decision) = &context.decisions.forward {
        let reason = super::place::decisions::reason(
            Rule::YourPins,
            decision,
            context.seen_before.saturating_add(1),
        );
        // Choosing the sender is a relation, so only the proof is missing.
        hits.add(reason, context.is_proven());
    }
    let is_new_text = hits.has(Rule::NewText)
        && context.seen_before == 0
        // With little history every text is new, and that says nothing.
        && !context.is_history_short;
    let asks = context
        .counted()
        .any(|finding| finding.what == What::Demand);
    let counts = hits.is_urgent() || asks || is_new_text;
    if counts || context.names_hidden_object() {
        for (object, source) in context.own_objects() {
            let mut names = fact(Rule::YourPins, ReasonValue::Names(object));
            names.source = Some(source);
            hits.add(names, counts && context.is_sure());
        }
    }
}

fn has_quote(context: &Context) -> bool {
    let mut texts = context.evidence.content.alternatives.iter();
    texts.any(|text| text.pieces(SectionKind::Quoted).next().is_some())
}

/// R10.
fn not_read_here(context: &Context, hits: &mut Hits) {
    for finding in &context.facts.text.findings {
        let is_demand = matches!(
            finding.what,
            What::Loss(_) | What::Deadline(_) | What::Demand
        );
        if finding.what == What::SeeQuote && has_quote(context) {
            let mut stands = fact(
                Rule::NotReadHere,
                ReasonValue::StandsIn(SectionKind::Quoted),
            );
            stands.source = Some(finding.source);
            hits.add(stands, false);
        }
        if is_demand && !finding.counts && finding.section != SectionKind::Newest {
            let mut stands = fact(Rule::NotReadHere, ReasonValue::StandsIn(finding.section));
            stands.source = Some(finding.source);
            hits.add(stands, false);
        }
    }
    let is_worth_a_look = context.is_known_person() || context.matters();
    for gap in &context.facts.gaps {
        let counts = match gap {
            Gap::File(_) => is_worth_a_look,
            // A provider's spam folder is full of mail nobody could read.
            _ => !context.is_in_spam_folder() || context.is_known(),
        };
        if counts {
            let reason = fact(Rule::NotReadHere, ReasonValue::NotRead(gap.clone()));
            hits.add(reason, false);
        }
    }
}
