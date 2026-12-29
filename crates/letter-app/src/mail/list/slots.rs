//! The parts of a mail row that carry one fact.

use chrono::{DateTime, TimeDelta, Utc};
use gpui::{AnyElement, App, FontWeight, div, prelude::*};
use letter_accounts::Account;
use letter_attention::MailKind;
use letter_core::Place;
use letter_mail::{FolderRole, MailFolder, MailScope, MessageSummary};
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
    /// A journey or a meeting begins.
    Begins(DateLabel),
    /// Letter took it for spam; on the server it is still in its folder.
    Spam,
    /// The same, in the list of all spam.
    SetAside,
    /// The provider took it for spam, and deletes it then.
    ByProvider(Option<DateLabel>),
}

impl Fact {
    pub fn of(message: &MessageSummary, facts: &RowFacts, session: &Session) -> Option<Self> {
        let now = Utc::now();
        if let Some(spam) = spam_fact(message, session, now) {
            return Some(spam);
        }
        let counts = !session.is_left_behind(message);
        if counts && message.place == Place::NeedsMe {
            let case = session.attention.case_of(&message.key);
            let due = case.map_or_else(|| Due::unread(now), |case| case.time_left(now));
            return Some(Self::Waits(due));
        }
        if counts && message.place == Place::Unclear {
            return Some(Self::Check);
        }
        let ahead = facts.begins.filter(|begins| *begins > now);
        ahead.map(|begins| Self::Begins(DateLabel::new(begins)))
    }

    pub fn words(self) -> String {
        match self {
            Self::Waits(due) => due.words(),
            Self::Check => t!("list.check").into_owned(),
            Self::Begins(at) => at.moment(),
            Self::Spam => t!("list.spam").into_owned(),
            Self::SetAside => t!("list.set_aside").into_owned(),
            Self::ByProvider(Some(until)) => {
                t!("list.by_provider_until", date = until.short()).into_owned()
            }
            Self::ByProvider(None) => t!("list.by_provider").into_owned(),
        }
    }

    pub fn edge(self) -> Option<Edge> {
        match self {
            Self::Waits(_) => Some(Edge::Waits),
            Self::Check => Some(Edge::Unclear),
            _ => None,
        }
    }

    pub fn show(self, cx: &App) -> AnyElement {
        match self {
            Self::Waits(due) => {
                Pennant::new(due.urgency(), self.words(), PENNANT).into_any_element()
            }
            Self::Check | Self::Spam | Self::SetAside | Self::ByProvider(_) => div()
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

/// Who took a mail for spam. A mail in the spam folder of its server is always
/// the provider's, unless the user has just put it there.
fn spam_fact(message: &MessageSummary, session: &Session, now: DateTime<Utc>) -> Option<Fact> {
    let mut folders = session.mail.folders.iter();
    let is_there =
        |folder: &MailFolder| folder.id == message.folder && folder.role == FolderRole::Spam;
    if folders.any(is_there) && !session.mail.moves.is_own(message.id) {
        let until = session
            .account(&message.account)
            .and_then(kept_for)
            .map(|time| message.arrival.at.unwrap_or(message.sent_at) + time);
        let until = until.filter(|until| *until > now);
        return Some(Fact::ByProvider(until.map(DateLabel::new)));
    }
    let is_all_spam = matches!(session.mail.scope, MailScope::Spam { .. });
    (message.place == Place::Spam).then_some(if is_all_spam {
        Fact::SetAside
    } else {
        Fact::Spam
    })
}

/// How long a provider keeps spam, where it says so.
fn kept_for(account: &Account) -> Option<TimeDelta> {
    const MONTH: [&str; 3] = ["imap.gmail.com", "imap.googlemail.com", "imap.mail.me.com"];
    let host = account.imap.host.as_str();
    let is_known = MONTH.iter().any(|known| host.eq_ignore_ascii_case(known));
    is_known.then(|| TimeDelta::days(30))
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
pub fn sender_mark(name: &str, facts: &RowFacts, is_unclear: bool, cx: &App) -> AnyElement {
    let doubt = facts.doubt.filter(|_| is_unclear);
    let machine = facts.is_from_machine.then_some(IconName::Mail);
    let Some(symbol) = doubt.or_else(|| sender_symbol(facts.sender)).or(machine) else {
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
