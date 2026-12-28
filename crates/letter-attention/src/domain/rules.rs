//! The raise rules R1 to R5 and R7 to R10.

use letter_core::{Gap, SectionKind};

use super::place::context::{Context, fact};
use crate::model::{
    facts::MailKind,
    finding::What,
    reason::{Reason, ReasonValue, Rule},
    sender::Relation,
};

mod invitation;

pub(crate) use invitation::{choose as choose_appointment, is_cancelled};

/// More reasons than this explain nothing.
const MAX_REASONS: usize = 8;

/// What a rule that fired asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lift {
    NeedsMe,
    Unclear,
}

pub(crate) struct Hit {
    pub reason: Reason,
    pub lift: Lift,
}

#[derive(Default)]
pub(crate) struct Hits {
    pub raised: Vec<Hit>,
    /// Bulk mail with urgent words that did not count.
    pub has_urgent_bulk: bool,
}

impl Hits {
    pub fn has(&self, rule: Rule) -> bool {
        self.raised.iter().any(|hit| hit.reason.rule == rule)
    }

    /// Only this rule fired.
    pub fn only(&self, rule: Rule) -> bool {
        self.has(rule) && self.raised.iter().all(|hit| hit.reason.rule == rule)
    }

    pub fn needs_me(&self) -> bool {
        self.raised.iter().any(|hit| hit.lift == Lift::NeedsMe)
    }

    /// Whether the mail threatens or sets a date.
    pub fn is_urgent(&self) -> bool {
        self.has(Rule::Loss) || self.has(Rule::DateAndRequest)
    }

    /// Whether anything speaks against the end of a case. A text nobody decided
    /// about (R5) is no objection by itself. Otherwise an important provider
    /// could never close a ticket. Neither is a subject that only repeats the
    /// name of the case: "Abuse report: the ticket has been closed".
    pub fn object_to_end(&self, repeats_title: bool) -> bool {
        self.has_urgent_bulk
            || self
                .raised
                .iter()
                .filter(|hit| !(repeats_title && hit.reason.is_from_subject()))
                .any(|hit| !matches!(hit.reason.rule, Rule::NewText | Rule::YourPins))
    }

    fn add(&mut self, reason: Reason, is_needed: bool) {
        let lift = if is_needed {
            Lift::NeedsMe
        } else {
            Lift::Unclear
        };
        self.raised.push(Hit { reason, lift });
    }

    /// The reasons, the strongest first.
    pub fn reasons(&self) -> Vec<Reason> {
        let mut reasons: Vec<Reason> = Vec::new();
        for hit in &self.raised {
            // Both alternatives of a mail say the same words.
            let is_new = !reasons
                .iter()
                .any(|known| known.rule == hit.reason.rule && known.value == hit.reason.value);
            if is_new {
                reasons.push(hit.reason.clone());
            }
        }
        reasons.sort_by_key(|reason| rank(reason.rule));
        reasons.truncate(MAX_REASONS);
        reasons
    }
}

/// 5.3: loss, date, answer, question, new text, pin.
fn rank(rule: Rule) -> usize {
    [
        Rule::Loss,
        Rule::DateAndRequest,
        Rule::MyMailFailed,
        Rule::Invitation,
        Rule::MyThread,
        Rule::KnownPerson,
        Rule::NewText,
        Rule::YourPins,
        Rule::NotReadHere,
    ]
    .iter()
    .position(|other| *other == rule)
    .unwrap_or(usize::MAX)
}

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
    let is_strange_bulk = context.facts.is_bulk && !context.is_known();
    if is_strange_bulk && !speaks_of_mine && (losses.is_empty() || dates.is_empty()) {
        hits.has_urgent_bulk = true;
        return;
    }
    let is_sure = context.is_sure();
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
    if context.is_mere_receipt() || context.facts.failure.is_some() {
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
    let is_person = context.is_known_person() || context.facts.kind == MailKind::Person;
    let is_decided = context
        .decisions
        .is_decided(is_person, context.is_important());
    if !context.matters() || is_decided || context.is_worded_receipt_for_me() {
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
        let answer = if failure.explanation.is_empty() {
            failure.status.clone()
        } else {
            failure.explanation.clone()
        };
        let reason = fact(Rule::MyMailFailed, ReasonValue::NotDelivered(answer));
        hits.add(reason, *is_mine || context.is_sure());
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
    if hits.is_urgent() || asks || is_new_text {
        for (object, source) in context.own_objects() {
            let mut names = fact(Rule::YourPins, ReasonValue::Names(object));
            names.source = Some(source);
            hits.add(names, context.is_sure());
        }
    }
}

/// R10.
fn not_read_here(context: &Context, hits: &mut Hits) {
    for finding in &context.facts.text.findings {
        let is_demand = matches!(
            finding.what,
            What::Loss(_) | What::Deadline(_) | What::Demand
        );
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
