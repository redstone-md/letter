//! The words of the journal that are more than a text with a number.

use letter_attention::{Act, Target};
use letter_mail::ItemOutcome;
use rust_i18n::t;

use crate::shared::plural::plural;

/// Names that are written out; the others are counted.
const NAMED: usize = 3;

pub fn undo_name(name: &str) -> String {
    t!("bulk.job.undo", name = name).into_owned()
}

pub fn act_name(act: Act) -> String {
    let key = match act {
        Act::Done => "journal.act.done",
        Act::Later => "journal.act.later",
        Act::NeedsMe => "journal.act.needs_me",
        Act::AlwaysForward => "journal.act.forward",
        Act::StayVisible => "journal.act.visible",
        Act::Quiet => "journal.act.quiet",
        Act::Spam => "journal.act.spam",
        Act::NotSpam => "journal.act.not_spam",
        Act::NotACase => "journal.act.no_case",
        Act::ConfirmDate => "journal.act.date",
        Act::Pin => "journal.act.pin",
    };
    t!(key).into_owned()
}

/// How far a decision reaches, where it is more than the mail beside it.
pub fn decision_note(target: &Target) -> String {
    let key = match target {
        Target::Text(_) => "journal.reach.text",
        Target::Sender(_) => "journal.reach.sender",
        Target::Domain(_) | Target::Organisation(_) => "journal.reach.organisation",
        Target::Newsletter(_) => "journal.reach.newsletter",
        Target::Mail(_) | Target::Case(_) | Target::Object(_) => return String::new(),
    };
    t!(key).into_owned()
}

/// A target that no mail here stands for.
pub fn unnamed_target(target: &Target) -> String {
    match target {
        Target::Sender(name) | Target::Domain(name) => name.clone(),
        Target::Newsletter(_) if *target == Target::every_newsletter() => {
            t!("journal.every_newsletter").into_owned()
        }
        Target::Newsletter(name) => name.clone(),
        Target::Organisation(id) => id.as_str().to_owned(),
        Target::Object(object) => object.value.clone(),
        Target::Mail(_) | Target::Case(_) | Target::Text(_) => t!("journal.gone").into_owned(),
    }
}

/// Why a server did not change a mail as asked.
pub fn outcome_words(outcome: ItemOutcome, error: Option<&str>) -> String {
    let key = match outcome {
        ItemOutcome::Refused => match error {
            Some(error) => {
                return t!("journal.outcome.refused_because", reason = error).into_owned();
            }
            None => "journal.outcome.refused",
        },
        ItemOutcome::ChangedElsewhere => "journal.outcome.elsewhere",
        ItemOutcome::Gone => "journal.outcome.gone",
        ItemOutcome::Ambiguous => "journal.outcome.ambiguous",
        ItemOutcome::Waiting | ItemOutcome::Done | ItemOutcome::Unchanged => return String::new(),
    };
    t!(key).into_owned()
}

pub fn names<'a>(all: impl Iterator<Item = &'a str>) -> String {
    let all: Vec<_> = all.collect();
    let named = all.iter().take(NAMED).copied().collect::<Vec<_>>();
    let named = named.join(", ");
    match all.len().saturating_sub(NAMED) {
        0 => named,
        hidden => format!("{named} {}", plural("bulk.more_senders", hidden as u64)),
    }
}

/// A mail that is not on this computer any more.
pub fn gone() -> String {
    t!("journal.gone").into_owned()
}
