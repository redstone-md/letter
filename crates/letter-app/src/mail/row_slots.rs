//! The parts of a mail row that carry one fact.

use chrono::Utc;
use gpui::{AnyElement, App, FontWeight, div, prelude::*};
use letter_attention::MailKind;
use letter_core::Place;
use letter_mail::MessageSummary;
use rust_i18n::t;

use crate::{
    session::{RowFacts, Session},
    shared::{
        dates::DateLabel,
        due::Due,
        palette::Palette,
        ui::{Avatar, Edge, IconName, Pennant, dp, icon},
    },
};

const AVATAR: f32 = 22.;
const PENNANT: f32 = 22.;

/// The one fact at the right of a row: the first of these that is known.
#[derive(Debug, Clone, Copy)]
pub enum Fact {
    /// It waits for the user, with the time that is left.
    Waits(Due),
    /// Letter is not sure.
    Check,
    /// It was set aside as spam and still lies in its folder.
    SetAside,
    /// A journey or a meeting begins.
    Begins(DateLabel),
}

impl Fact {
    pub fn of(message: &MessageSummary, facts: RowFacts, session: &Session) -> Option<Self> {
        let now = Utc::now();
        let counts = !session.is_left_behind(message);
        if counts && message.place == Place::NeedsMe {
            let case = session.attention.case_of(&message.key);
            let due = case.map_or_else(|| Due::unread(now), |case| case.time_left(now));
            return Some(Self::Waits(due));
        }
        if counts && message.place == Place::Unclear {
            return Some(Self::Check);
        }
        if message.place == Place::Spam && !session.shows_spam() {
            return Some(Self::SetAside);
        }
        let ahead = facts.begins.filter(|begins| *begins > now);
        ahead.map(|begins| Self::Begins(DateLabel::new(begins)))
    }

    pub fn words(self) -> String {
        match self {
            Self::Waits(due) => due.words(),
            Self::Check => t!("list.check").into_owned(),
            Self::SetAside => t!("list.set_aside").into_owned(),
            Self::Begins(at) => at.moment(),
        }
    }

    pub fn edge(self) -> Option<Edge> {
        match self {
            Self::Waits(_) => Some(Edge::Waits),
            Self::Check => Some(Edge::Unclear),
            Self::SetAside | Self::Begins(_) => None,
        }
    }

    pub fn show(self, cx: &App) -> AnyElement {
        match self {
            Self::Waits(due) => {
                Pennant::new(due.urgency(), self.words(), PENNANT).into_any_element()
            }
            Self::Check | Self::SetAside => div()
                .text_color(Palette::of(cx).muted)
                .child(self.words())
                .into_any_element(),
            Self::Begins(_) => div()
                .font_weight(FontWeight::MEDIUM)
                .child(self.words())
                .into_any_element(),
        }
    }
}

/// People have initials, machines and shops an icon in one tone.
pub fn sender_symbol(kind: MailKind) -> Option<IconName> {
    match kind {
        MailKind::Person | MailKind::Unknown => None,
        MailKind::Infrastructure => Some(IconName::Infrastructure),
        MailKind::Money => Some(IconName::Money),
        MailKind::Travel => Some(IconName::Train),
        MailKind::Security => Some(IconName::Key),
        MailKind::Social => Some(IconName::Users),
        MailKind::Newsletter => Some(IconName::Newspaper),
        MailKind::Advert => Some(IconName::Megaphone),
    }
}

/// The mark of a sender. A doubt about them comes before anything else.
pub fn sender_mark(name: &str, facts: RowFacts, is_unclear: bool, cx: &App) -> AnyElement {
    let doubt = facts.doubt.filter(|_| is_unclear);
    let Some(symbol) = doubt.or_else(|| sender_symbol(facts.sender)) else {
        return Avatar::new(name.to_owned(), AVATAR).into_any_element();
    };
    div()
        .size(dp(AVATAR))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .child(icon(symbol, dp(16.), Palette::of(cx).ink))
        .into_any_element()
}
