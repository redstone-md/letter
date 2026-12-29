//! The quiet gate: whether a mail is a text the user approved (specification 5.5).
//!
//! It never asks what a new sentence means. Whatever the approved examples did
//! not have, and whatever they all had and this mail lacks, keeps the mail in
//! sight.

mod bounds;

use std::collections::HashSet;

use chrono::{DateTime, Utc};

use self::bounds::{is_quiet_text, is_text};
use super::{
    mask::loosened,
    place::{context::Context, newsletter},
    rules::Hits,
};
use crate::model::{
    approval::{Approval, ApprovalId, ApprovedText, GateAnswer, Proven},
    decision::{Act, DecidedBy, Decision, NewDecision, Target},
    facts::Facts,
    finding::What,
    incident::ServiceState,
    reason::{ReasonValue, Rule},
    sender::Standing,
};

/// Share of the required sentences that makes a mail a changed version.
const ALIKE_PERCENT: usize = 60;

/// How one mail stands to the approved texts of its sender.
#[derive(Default)]
pub(crate) struct Approved {
    /// The latest decision about a text that this mail is.
    pub decision: Option<Decision>,
    /// Of `decision`, or of a trial that covers the mail.
    quiet: Option<ApprovalId>,
    trial: Option<(ApprovalId, DateTime<Utc>)>,
    /// The first proof that fails for the quiet text that comes closest.
    failed: Option<Proven>,
}

impl ApprovedText {
    /// Whether a mail is this text. What else keeps it in sight only the rules
    /// know.
    pub fn covers(&self, facts: &Facts) -> bool {
        is_quiet_text(self, facts).is_ok()
    }
}

impl Approved {
    pub fn find(approvals: &[Approval], facts: &Facts, at: DateTime<Utc>) -> Self {
        let mut found = Self::default();
        for approval in approvals {
            let is_quiet = approval.act == Act::Quiet;
            let is_trial = approval.trial_until.is_some();
            let is_over = approval.trial_until.is_some_and(|until| until <= at);
            if is_over || (is_trial && !is_quiet) {
                continue;
            }
            match check(approval, facts) {
                Ok(()) if is_trial => {
                    let is_newer = found.trial.is_none_or(|(_, kept)| kept < approval.at);
                    if is_newer {
                        found.trial = Some((approval.id, approval.at));
                    }
                }
                Ok(()) => {
                    let kept = found.decision.as_ref();
                    if kept.is_none_or(|kept| (kept.at, kept.id) < (approval.at, approval.decision))
                    {
                        found.decision = Some(decision_of(approval));
                        found.quiet = is_quiet.then_some(approval.id);
                    }
                }
                Err(failed) => {
                    if is_quiet {
                        found.failed = found.failed.max(Some(failed));
                    }
                }
            }
        }
        found
    }
}

/// Whether a mail resembles a decided text and is another one.
pub(crate) fn is_other_version(approval: &Approval, facts: &Facts) -> bool {
    approval.trial_until.is_none()
        && check(approval, facts).is_err()
        && resembles(&approval.text, facts)
}

/// Runs the gate for a message whose raise rules have spoken. `None` when the
/// user made nothing of this sender quiet.
pub(crate) fn judge(context: &Context, hits: &Hits) -> Option<GateAnswer> {
    let decisions = &context.decisions;
    let approved = &decisions.approved;
    let earlier = first_doubt(context, hits);
    let answer = |quiet| Some(earlier.map_or(quiet, GateAnswer::Refused));
    // The mask hides the numbers and addresses of an approved text, not one that
    // is unlike all the user has seen there. Those of a newsletter are its
    // content.
    let odd = context.unusual.map(|_| Proven::IsNotRaised);
    let about_text = |quiet| Some(earlier.or(odd).map_or(quiet, GateAnswer::Refused));
    if let Some(mail) = &decisions.mail {
        // It stays where it is, and a later trial still says what would be.
        let (id, at) = approved.trial?;
        let is_later = mail.content.act == Act::StayVisible && mail.at < at;
        return is_later
            .then(|| about_text(GateAnswer::WouldBeQuiet(id)))
            .flatten();
    }
    let latest = decisions.text.as_ref();
    if let Some(id) = approved.quiet
        && latest.is_some_and(|decision| decision.content.act == Act::Quiet)
    {
        return about_text(GateAnswer::Quiet(id));
    }
    if let Some((id, at)) = approved.trial
        && latest.is_none_or(|decision| decision.at < at)
    {
        return about_text(GateAnswer::WouldBeQuiet(id));
    }
    if latest.is_none()
        && let Some(bulk) = &decisions.bulk
    {
        if bulk.is_general {
            // The general consent is for mail that would be ordinary anyway.
            let is_plain = newsletter::asks_for_nothing(context) && !context.is_important();
            if earlier.is_none() && is_plain {
                return Some(GateAnswer::QuietBulk);
            }
        } else if context.is_important() || demands(context) || !hits.raised.is_empty() {
            return Some(GateAnswer::Refused(Proven::IsNotRaised));
        } else if is_borrowed(context, &bulk.decision) {
            let doubt = earlier.map_or(Proven::IsTheSender, |it| it.min(Proven::IsTheSender));
            return Some(GateAnswer::Refused(doubt));
        } else {
            return answer(GateAnswer::QuietBulk);
        }
    }
    let failed = approved.failed?;
    Some(GateAnswer::Refused(
        earlier.map_or(failed, |doubt| doubt.min(failed)),
    ))
}

/// What the text itself cannot prove.
fn first_doubt(context: &Context, hits: &Hits) -> Option<Proven> {
    if context.has_gap() || !is_complete(context.facts) {
        Some(Proven::IsComplete)
    } else if is_raised(context, hits) {
        Some(Proven::IsNotRaised)
    } else if !context.is_proven() {
        Some(Proven::IsTheSender)
    } else {
        None
    }
}

/// Counted or not. That nobody decided about the text yet (R5) is what an
/// approval answers, so it is no objection.
fn is_raised(context: &Context, hits: &Hits) -> bool {
    let is_only_new = |rule, value: &ReasonValue| match rule {
        Rule::NewText => true,
        Rule::YourPins => {
            matches!(value, ReasonValue::Names(_))
                && !demands(context)
                && !context.names_hidden_object()
        }
        _ => false,
    };
    hits.has_uncounted_words
        || hits
            .raised
            .iter()
            .any(|hit| !is_only_new(hit.reason.rule, &hit.reason.value))
        || context.facts.answers.is_some()
        || context.is_known_person()
        || context.case.is_some()
}

/// Anybody can write the name of a list into a mail. A sender who never wrote
/// before the user decided is not the one the decision was about.
fn is_borrowed(context: &Context, decision: &Decision) -> bool {
    matches!(decision.content.target, Target::Newsletter(_))
        && context.is_first_mail
        && decision.at < context.at
}

fn demands(context: &Context) -> bool {
    context
        .counted()
        .any(|finding| finding.what == What::Demand)
}

/// Items 0, 2 and 4 to 6 decide for every act, 7 and 8 only for Quiet.
fn check(approval: &Approval, facts: &Facts) -> Result<(), Proven> {
    if !is_complete(facts) {
        return Err(Proven::IsComplete);
    }
    if facts.sender.standing != Standing::Proven {
        return Err(Proven::IsTheSender);
    }
    if approval.act != Act::Quiet {
        return is_text(&approval.text, facts);
    }
    is_quiet_text(&approval.text, facts)?;
    has_its_end(&approval.text, facts)?;
    speaks_for_itself(&approval.text, facts)
}

pub(crate) fn is_complete(facts: &Facts) -> bool {
    !facts.prints.is_empty() && facts.prints.iter().all(|print| print.is_complete)
}

/// Trouble is only quiet while Letter watches for its end.
fn has_its_end(text: &ApprovedText, facts: &Facts) -> Result<(), Proven> {
    let state = facts.state.as_ref().map(|notice| notice.state);
    let is_watched = text.state != Some(ServiceState::Trouble) || !text.ended_by.is_empty();
    (state == text.state && is_watched && !facts.has_unclear_state)
        .then_some(())
        .ok_or(Proven::HasItsEnd)
}

/// A text without one lasting sentence says nothing that could be approved.
pub(crate) fn speaks_for_itself(text: &ApprovedText, facts: &Facts) -> Result<(), Proven> {
    let mut findings = facts.text.findings.iter();
    let points_elsewhere = findings.any(|finding| finding.what == What::PointsElsewhere);
    let says_something = text.parts.iter().all(|part| !part.required.is_empty());
    (says_something && !points_elsewhere)
        .then_some(())
        .ok_or(Proven::SpeaksForItself)
}

/// Close enough to be called a changed version, never to lower a mail.
fn resembles(text: &ApprovedText, facts: &Facts) -> bool {
    let has_words = text.subject_mask.chars().any(char::is_alphabetic);
    facts.prints.iter().any(|print| {
        let same = has_words && loosened(&print.subject_mask) == loosened(&text.subject_mask);
        same || text.parts.iter().any(|part| {
            let present: HashSet<_> = print.sentences.iter().collect();
            let shared = part.required.iter().filter(|it| present.contains(it));
            let shared = shared.count();
            shared > 0 && shared * 100 >= part.required.len() * ALIKE_PERCENT
        })
    })
}

fn decision_of(approval: &Approval) -> Decision {
    Decision {
        id: approval.decision,
        at: approval.at,
        content: NewDecision {
            by: DecidedBy::You,
            act: approval.act,
            target: Target::Text(approval.text.keys.clone()),
        },
        undone_at: None,
    }
}
