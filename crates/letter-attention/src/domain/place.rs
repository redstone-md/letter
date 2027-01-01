//! The order of decision.

use chrono::TimeDelta;
use letter_core::{Place, PortError};

mod again;
mod alert;
pub(crate) mod code;
pub(crate) mod confirming;
pub(crate) mod context;
pub(crate) mod decisions;
mod grouping;
mod in_case;
mod junk;
pub(crate) mod kind;
pub(crate) mod marks;
pub(crate) mod newsletter;
mod outgoing;
pub(crate) mod reader;
mod release;
mod second_look;
mod unraised;

pub(crate) use self::again::is_said_here;
use self::context::{Context, fact};
use super::{
    cases::{self, Joined},
    gate,
    rules::{self, Hits},
};
use crate::{
    model::{
        alert::AlertRequest,
        approval::{GateAnswer, Proven},
        case::CaseChange,
        decision::Act,
        placement::UnclearGroup,
        reason::{Reason, ReasonValue, Rule},
    },
    ports::{history::History, ledger::Ledger, second_opinion::SecondOpinion},
};

/// The same message in a second account opens no second case for this long.
const COPY_DAYS: i64 = 30;

/// A placement before the rule version is put on it.
pub(crate) struct Decided {
    pub place: Place,
    pub reasons: Vec<Reason>,
    pub case: CaseChange,
    pub alert: Option<AlertRequest>,
    pub group: Option<UnclearGroup>,
    pub gate: Option<GateAnswer>,
}

impl Context<'_> {
    fn is_quiet_by_general_consent(&self, decided: &Decided) -> bool {
        let bulk = self.decisions.bulk.as_ref();
        decided.place == Place::Quiet
            && decided.gate == Some(GateAnswer::QuietBulk)
            && bulk.is_some_and(|bulk| bulk.is_general)
    }
}

impl Decided {
    fn plain(place: Place, reasons: Vec<Reason>) -> Self {
        Self {
            place,
            reasons,
            case: CaseChange::None,
            alert: None,
            group: None,
            gate: None,
        }
    }
}

/// Steps 1 to 7 of specification 5.2.
pub(crate) fn decide(context: &Context, ledger: &dyn Ledger) -> Result<Decided, PortError> {
    if context.evidence.is_outgoing {
        return outgoing::place(context, ledger);
    }
    let hits = rules::raise(context);
    let gate = gate::judge(context, &hits);
    let mut decided = if let Some(chosen) = about_this_mail(context, &hits) {
        chosen
    } else if let Some(joined) = &context.case {
        in_case::place(context, joined, &hits, ledger)?
    } else if let Some(spam) = junk::by_signs(context) {
        spam
    } else if hits.needs_me() {
        open_case(context, &hits, ledger)?
    } else {
        without_case(context, &hits, gate.as_ref())
    };
    decided.gate = gate;
    if decided.alert.as_ref().is_none_or(alert::is_quiet)
        && let Some(code) = alert::for_code(context, decided.place)
    {
        decided.alert = Some(code);
    }
    if context.is_in_spam_folder() && decided.place != Place::Spam {
        let found = fact(Rule::Spam, ReasonValue::FoundInSpam);
        decided.reasons.push(found);
    }
    Ok(decided)
}

/// What the second reader makes of a mail the rules have placed.
pub(crate) fn read_again(
    context: &mut Context,
    decided: Decided,
    ledger: &dyn Ledger,
    reader: &dyn SecondOpinion,
    history: &dyn History,
) -> Result<Decided, PortError> {
    if !context.is_quiet_by_general_consent(&decided) {
        let mut decided = release::release(context, decided, ledger, reader, history)?;
        second_look::second_look(context, &mut decided, reader, history)?;
        return Ok(decided);
    }
    // "All newsletters are quiet" was said about none in particular. One that
    // would come into sight without it does so.
    let consent = context.decisions.bulk.take();
    let mut seen = decide(context, ledger)?;
    second_look::second_look(context, &mut seen, reader, history)?;
    context.decisions.bulk = consent;
    let is_noticed = |reason: &Reason| reason.rule == Rule::SecondOpinion;
    if seen.place != Place::Unclear || !seen.reasons.iter().any(is_noticed) {
        return Ok(decided);
    }
    seen.gate = Some(GateAnswer::Refused(Proven::IsNotRaised));
    Ok(seen)
}

/// What the user said about exactly this message. Once it stands in a case, the
/// case says where it is, unless the user took it out.
fn about_this_mail(context: &Context, hits: &Hits) -> Option<Decided> {
    let decision = context.decisions.mail.as_ref()?;
    let is_in_case = context.case.as_ref().is_some_and(Joined::is_known_news);
    if is_in_case && !matches!(decision.content.act, Act::Spam | Act::NotACase) {
        return None;
    }
    let place = match decision.content.act {
        Act::NeedsMe | Act::AlwaysForward => Place::NeedsMe,
        Act::Later => Place::Later,
        Act::Spam => Place::Spam,
        Act::Done | Act::StayVisible | Act::NotACase => Place::Ordinary,
        Act::NotSpam | Act::Quiet | Act::ConfirmDate | Act::Pin => return None,
    };
    let chosen = decisions::reason(Rule::Decision, decision, 1);
    let mut reasons = hits.reasons();
    if place == Place::NeedsMe {
        reasons.push(chosen);
    } else {
        reasons.insert(0, chosen);
    }
    let mut decided = Decided::plain(place, reasons);
    if place == Place::NeedsMe {
        // The user is looking at it, so there is nothing to announce.
        let mut draft = cases::draft(context, hits);
        draft.reasons.clone_from(&decided.reasons);
        decided.case = CaseChange::Open(Box::new(draft));
    }
    Some(decided)
}

/// Somebody waits for the user, and no case knows about it yet.
fn open_case(context: &Context, hits: &Hits, ledger: &dyn Ledger) -> Result<Decided, PortError> {
    let since = context
        .at
        .checked_sub_signed(TimeDelta::days(COPY_DAYS))
        .unwrap_or(context.at);
    if let Some(joined) = Joined::find_copy(context.evidence, since, ledger)? {
        return in_case::place(context, &joined, hits, ledger);
    }
    let mut draft = cases::draft(context, hits);
    draft.reasons.extend(junk::warnings(context));
    let reasons = draft.reasons.clone();
    Ok(Decided {
        case: CaseChange::Open(Box::new(draft)),
        alert: Some(alert::for_case(context, hits, context.is_awaited)),
        ..Decided::plain(Place::NeedsMe, reasons)
    })
}

fn without_case(context: &Context, hits: &Hits, gate: Option<&GateAnswer>) -> Decided {
    if !hits.raised.is_empty() {
        return unraised::unclear(context, hits);
    }
    if let Some(quiet) = unraised::quiet(context, gate) {
        return quiet;
    }
    unraised::by_decision(context)
        .or_else(|| (!hits.has_urgent_bulk).then(|| junk::by_words(context))?)
        .or_else(|| (!hits.has_urgent_bulk).then(|| unraised::ordinary(context))?)
        .unwrap_or_else(|| unraised::unclear(context, hits))
}
