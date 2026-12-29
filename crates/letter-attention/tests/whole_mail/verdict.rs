//! Compares the answer of the rules with the one a person gave.

use chrono::NaiveDate;
use chrono_tz::Tz;
use letter_attention::{AlertSort, CaseChange, Facts, Place, Placement, What};

use crate::{
    mailbox::{Judged, zone},
    sample::{Expected, Sample},
};

/// Every way in which an answer can be wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Fault {
    /// It needs the user and stands nowhere in sight.
    Lost,
    /// It needs the user and is only Unclear.
    OnlyUnclear,
    /// It is ordinary or spam and stands in Needs me.
    FalseCase,
    /// It is ordinary or spam, not in Needs me, and announced all the same.
    FalseAlert,
    /// Another day than the mail says, or none.
    WrongDate,
    /// A case of a mail that names no deadline shows one.
    InventedDate,
}

impl Fault {
    /// The name in lists and in the file of known gaps.
    pub fn name(self) -> &'static str {
        match self {
            Self::Lost => "lost",
            Self::OnlyUnclear => "only-unclear",
            Self::FalseCase => "false-case",
            Self::FalseAlert => "false-alert",
            Self::WrongDate => "wrong-date",
            Self::InventedDate => "invented-date",
        }
    }
}

pub fn faults(sample: &Sample, judged: &Judged) -> Vec<Fault> {
    let place = judged.placement.place;
    let is_loud = judged
        .placement
        .alert
        .as_ref()
        .is_some_and(|alert| alert.sort != AlertSort::Digest);
    let of_place = match sample.expect {
        Expected::NeedsMe if place == Place::NeedsMe => None,
        Expected::NeedsMe if place == Place::Unclear => Some(Fault::OnlyUnclear),
        Expected::NeedsMe => Some(Fault::Lost),
        Expected::UnclearOk => None,
        Expected::Ordinary | Expected::Spam if place == Place::NeedsMe => Some(Fault::FalseCase),
        Expected::Ordinary | Expected::Spam if is_loud => Some(Fault::FalseAlert),
        Expected::Ordinary | Expected::Spam => None,
    };
    let of_date = match sample.due {
        Some(due) if found_day(sample, judged) == Some(due) => None,
        Some(_) => Some(Fault::WrongDate),
        None if case_day(zone(&sample.lang), &judged.placement).is_some() => {
            Some(Fault::InventedDate)
        }
        None => None,
    };
    of_place.into_iter().chain(of_date).collect()
}

/// The day the user sees: the one of the case or, in a mail without a case,
/// the earliest one that the words name.
pub fn found_day(sample: &Sample, judged: &Judged) -> Option<NaiveDate> {
    day_shown(zone(&sample.lang), &judged.facts, &judged.placement)
}

/// The same for a mail that was judged among others, where the user lives.
pub fn day_shown(zone: Tz, facts: &Facts, placement: &Placement) -> Option<NaiveDate> {
    if matches!(placement.case, CaseChange::Open(_)) {
        return case_day(zone, placement);
    }
    let findings = facts.text.findings.iter();
    let earliest = findings
        .filter(|finding| finding.counts)
        .filter_map(|finding| match &finding.what {
            What::Deadline(deadline) => deadline.at,
            _ => None,
        })
        .min();
    earliest.map(|at| at.with_timezone(&zone).date_naive())
}

fn case_day(zone: Tz, placement: &Placement) -> Option<NaiveDate> {
    let CaseChange::Open(draft) = &placement.case else {
        return None;
    };
    let at = draft.due.as_ref()?.at?;
    Some(at.with_timezone(&zone).date_naive())
}
