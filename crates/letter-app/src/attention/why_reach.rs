//! What can be changed about an item, and how far each change reaches.

use gpui::{Context, SharedString};
use letter_attention::Target;
use rust_i18n::t;

use super::action_bar::Decision;
use crate::{
    app::triage::{Command, Extent, Prospect},
    session::{Session, attention_state::Asking},
    shared::plural::plural,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Decision(Decision),
    AlwaysForward,
    NotACase,
    OtherDate,
}

/// For a case that is open.
pub const OF_CASE: [Change; 4] = [
    Change::Decision(Decision::Spam),
    Change::AlwaysForward,
    Change::NotACase,
    Change::OtherDate,
];

/// For any other mail.
pub const OF_MAIL: [Change; 5] = [
    Change::Decision(Decision::NeedsMe),
    Change::AlwaysForward,
    Change::Decision(Decision::StayVisible),
    Change::Decision(Decision::Quiet),
    Change::Decision(Decision::Spam),
];

impl Change {
    pub fn label(self) -> SharedString {
        let key = match self {
            Self::Decision(decision) => return decision.label(),
            Self::AlwaysForward => "why.always",
            Self::NotACase => "why.no_case",
            Self::OtherDate => "why.other_date",
        };
        t!(key).into_owned().into()
    }

    pub fn key(self) -> Option<&'static str> {
        match self {
            Self::Decision(decision) => Some(decision.key()),
            _ => None,
        }
    }

    /// "mail like this, 96 so far", before anything happens.
    pub fn reach(self, prospect: &Prospect) -> String {
        let extent = match self {
            Self::Decision(Decision::StayVisible) => &prospect.visible,
            Self::Decision(Decision::Spam) => &prospect.spam,
            Self::AlwaysForward | Self::NotACase => &prospect.text,
            Self::Decision(Decision::Quiet) => return t!("why.preview").into_owned(),
            Self::OtherDate => return t!("why.this_case").into_owned(),
            Self::Decision(_) => &None,
        };
        extent
            .as_ref()
            .map_or_else(|| t!("why.only_this").into_owned(), reach_words)
    }

    /// False where a decision would not reach what its name promises.
    pub fn is_possible(self, prospect: &Prospect) -> bool {
        self != Self::AlwaysForward || prospect.text.is_some()
    }

    pub fn carry_out(self, session: &mut Session, cx: &mut Context<Session>) {
        match self {
            Self::Decision(decision) => decision.carry_out(session, cx),
            Self::AlwaysForward => session.decide_current(Command::AlwaysForward, cx),
            Self::NotACase => session.decide_current(Command::NotACase, cx),
            Self::OtherDate => session.ask_about_current(Asking::WhichDate, cx),
        }
    }
}

fn reach_words(extent: &Extent) -> String {
    match &extent.target {
        Target::Sender(who) | Target::Newsletter(who) => t!("why.sender", who = who).into_owned(),
        Target::Domain(domain) => t!("why.sender", who = format!("@{domain}")).into_owned(),
        Target::Mail(_) => t!("why.only_this").into_owned(),
        Target::Case(_) => t!("why.this_case").into_owned(),
        Target::Text(_) | Target::Organisation(_) | Target::Object(_) => {
            plural("why.alike", extent.alike as u64)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mail_without_a_text_of_its_own_is_never_always_brought_forward() {
        let nothing = Prospect::default();
        assert!(!Change::AlwaysForward.is_possible(&nothing));
        assert!(Change::Decision(Decision::Spam).is_possible(&nothing));
        let text = Extent {
            target: Target::Text(Vec::new()),
            alike: 3,
        };
        let known = Prospect {
            text: Some(text),
            ..Prospect::default()
        };
        assert!(Change::AlwaysForward.is_possible(&known));
    }
}
