//! What the page says about a group.

use letter_attention::Target;
use rust_i18n::t;

use crate::{
    app::{
        groups::{NoticeGroup, Standing, StreamState},
        triage::Consent,
    },
    shared::{dates::DateLabel, due::span, ui::IconName},
};

/// "for 3 h, usually 9 min", "normal since 08:40", or when it last came.
pub fn state_words(group: &NoticeGroup) -> String {
    match group.state {
        Some(StreamState::Trouble { since }) => {
            let time = span(chrono::Utc::now() - since);
            match group.usual {
                Some(usual) => t!("groups.open_usual", time = time, usual = span(usual)),
                None => t!("groups.open", time = time),
            }
        }
        Some(StreamState::Normal { since }) => {
            t!("groups.normal", time = DateLabel::new(since).since())
        }
        None => t!("groups.last", time = DateLabel::new(group.last_at).since()),
    }
    .into_owned()
}

/// What the user decided, with its sign.
pub fn standing_words(standing: &Standing) -> (Option<IconName>, String) {
    let (symbol, words) = match standing {
        Standing::Undecided => (None, t!("groups.undecided")),
        Standing::StaysVisible { .. } => (Some(IconName::Eye), t!("groups.visible")),
        Standing::Quiet(_) => (Some(IconName::Bell), t!("groups.quiet")),
        Standing::Applying(_) => (Some(IconName::Bell), t!("groups.applying")),
        Standing::Partly(_) => (Some(IconName::Bell), t!("groups.partly")),
        Standing::Trial(_) => (Some(IconName::Hourglass), t!("groups.trial")),
    };
    (symbol, words.into_owned())
}

/// The same as a sentence, with the date and how it came to that.
pub fn standing_sentence(standing: &Standing) -> String {
    let date = |at| DateLabel::new(at).day();
    match standing {
        Standing::Undecided => t!("groups.long.undecided"),
        Standing::StaysVisible { since } => t!("groups.long.visible", date = date(*since)),
        Standing::Quiet(agreement) if is_every_newsletter(&agreement.consent) => {
            t!("groups.long.with_all", date = date(agreement.at))
        }
        Standing::Quiet(agreement) => t!("groups.long.quiet", date = date(agreement.at)),
        Standing::Applying(agreement) => {
            t!("groups.long.applying", date = date(agreement.at))
        }
        Standing::Partly(agreement) => t!("groups.long.partly", date = date(agreement.at)),
        Standing::Trial(agreement) => {
            let until = agreement.trial_until.unwrap_or(agreement.at);
            t!("groups.long.trial", date = date(until))
        }
    }
    .into_owned()
}

pub fn is_every_newsletter(consent: &Consent) -> bool {
    matches!(consent, Consent::Newsletter(target) if *target == Target::every_newsletter())
}
