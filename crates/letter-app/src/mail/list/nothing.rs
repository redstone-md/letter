//! Why a list is empty: still reading, nothing found, or really empty, with
//! the time of the last look.

use gpui::{Context, Div};
use letter_mail::{FolderRole, MailFolder, MailScope};
use rust_i18n::t;

use super::ListPane;
use crate::{
    accounts::{checking, failure_words, last_check, summary},
    session::Session,
    shared::{
        plural::{capitalized, plural},
        ui::{IconName, empty_state},
    },
};

impl ListPane {
    pub(super) fn nothing(&self, cx: &Context<Self>) -> Div {
        let session = self.session.read(cx);
        let mail = &session.mail;
        if let Some(words) = never_read(session) {
            return empty_state(IconName::Alert, words, cx);
        }
        let is_search = !mail.query.is_empty();
        if !is_search && let Some(words) = on_its_way(session) {
            return empty_state(IconName::Refresh, words, cx);
        }
        if !is_search && let Some(words) = checking(session) {
            return empty_state(IconName::Refresh, words, cx);
        }
        let empty = if is_search || !mail.chips.is_empty() {
            t!("list.nothing_found")
        } else if session.is_messenger() {
            t!("chat.empty")
        } else {
            t!("list.empty")
        };
        let gaps = not_searched(session).filter(|_| is_search);
        // The words alone would claim too much.
        let plain = empty.trim_end_matches('.');
        if let Some(gaps) = gaps {
            return empty_state(IconName::Alert, format!("{plain}. {gaps}."), cx);
        }
        if (is_search || mail.account_filter.is_none()) && !session.health.is_everything_read() {
            let words = format!("{plain}. {}.", summary(session));
            return empty_state(IconName::Alert, words, cx);
        }
        if is_search || !mail.chips.is_empty() {
            return empty_state(IconName::Search, empty.into_owned(), cx);
        }
        let text = match last_check(session, mail.account_filter.as_ref()) {
            Some(time) => format!("{empty} {}", t!("list.checked", time = time)),
            None => empty.into_owned(),
        };
        empty_state(IconName::Inbox, text, cx)
    }
}

/// The mailbox on screen never let Letter in.
fn never_read(session: &Session) -> Option<String> {
    let account = session.mail.account_filter.as_ref()?;
    let mailbox = session.health.mailbox(account)?;
    let is_empty = session
        .mail
        .holdings
        .get(account)
        .is_none_or(|held| held.local == 0);
    (is_empty && !mailbox.is_read() && mailbox.last_read().is_none()).then(|| {
        let why = failure_words(mailbox, session.account(account)).join(", ");
        t!("list.never_read", why = why).into_owned()
    })
}

/// Mail of this folder that the server has and Letter not yet.
fn on_its_way(session: &Session) -> Option<String> {
    let mail = &session.mail;
    let missing = match &mail.scope {
        MailScope::Role { account, role } => mail.missing_in(|folder| {
            folder.role == *role && account.as_ref().is_none_or(|it| *it == folder.account)
        }),
        MailScope::Folder(id) => mail.missing_in(|folder| folder.id == *id),
        MailScope::Spam { account } => mail.missing_in(|folder| {
            folder.role == FolderRole::Spam
                && account.as_ref().is_none_or(|it| *it == folder.account)
        }),
        MailScope::Place { .. } | MailScope::Unread { .. } => 0,
    };
    (missing > 0).then(|| plural("list.on_its_way", missing))
}

/// What a search could not look at, because it is not here yet.
fn not_searched(session: &Session) -> Option<String> {
    let mail = &session.mail;
    let is_meant = |folder: &MailFolder| {
        let account = mail.account_filter.as_ref();
        account.is_none_or(|it| *it == folder.account)
    };
    let spam = mail.missing_in(|it| is_meant(it) && it.role == FolderRole::Spam);
    let others = mail.missing_in(|it| is_meant(it) && it.role != FolderRole::Spam);
    let words: Vec<_> = [("list.spam_missing", spam), ("list.others_missing", others)]
        .into_iter()
        .filter(|(_, count)| *count > 0)
        .map(|(key, count)| plural(key, count))
        .collect();
    (!words.is_empty()).then(|| capitalized(&words.join(", ")))
}
