//! How the state of a mailbox is said in words.

use chrono::{DateTime, TimeDelta, Utc};
use gpui::{App, Entity};
use letter_accounts::{Account, AccountId, SignIn};
use letter_mail::{AccountState, FailureKind, SpaceLevel};
use rust_i18n::t;

use super::import_list::usual_service;
use crate::{
    session::{Mailbox, Session},
    shared::{
        dates::DateLabel,
        due::span,
        phrase::colon,
        plural::{grouped, plural},
        ui::{Button, FaultLine},
    },
};

/// What is lost when an account is not read, why, and what helps.
pub fn fault_line(session: &Entity<Session>, id: &AccountId, cx: &App) -> Option<FaultLine> {
    let state = session.read(cx);
    if state.health.is_read(id) {
        return None;
    }
    let (account, mailbox) = (state.account(id)?.clone(), state.health.mailbox(id)?);
    let mut text = format!("{} {}", account.address, state_words(mailbox));
    let causes = failure_words(mailbox, Some(&account));
    if !causes.is_empty() {
        text = colon(&text, causes.join(", "));
    }
    let remedy = remedy(session, &account, &mailbox.state);
    Some(FaultLine::new(text).action(remedy))
}

/// The one thing that helps a mailbox that is not read: a new sign-in, where
/// also the servers can be corrected, or only another try.
pub(super) fn remedy(session: &Entity<Session>, account: &Account, state: &AccountState) -> Button {
    let needs_form = matches!(
        state,
        AccountState::NotRead { reason, .. }
            if reason.needs_user() || *reason == FailureKind::ServerNotFound
    );
    let is_new = matches!(
        state,
        AccountState::NotRead {
            reason: FailureKind::NotSignedIn,
            ..
        }
    );
    let label = if is_new {
        t!("sign_in.first")
    } else if needs_form {
        t!("sign_in.again")
    } else {
        t!("health.try_again")
    };
    let id = gpui::SharedString::from(format!("repair {}", account.address));
    let (session, account) = (session.clone(), account.clone());
    Button::new(id, label).small().on_click(move |_, _, cx| {
        // The row below would open the choices of the mailbox.
        cx.stop_propagation();
        session.update(cx, |session, cx| {
            if needs_form {
                session.repair_account(&account, cx);
            } else {
                session.synchronize_account(&account.id);
            }
        });
    })
}

/// For a mailbox that is read and cannot send.
pub(super) fn sign_in_again(session: &Entity<Session>, account: &Account) -> Button {
    let id = gpui::SharedString::from(format!("repair {}", account.address));
    let (session, account) = (session.clone(), account.clone());
    let button = Button::new(id, t!("sign_in.again")).small();
    button.on_click(move |_, _, cx| {
        cx.stop_propagation();
        session.update(cx, |session, cx| session.repair_account(&account, cx));
    })
}

const NEVER_ASKED: AccountState = AccountState::NotRead {
    since: None,
    reason: FailureKind::Other,
};

/// How long ago the server answered. Of several accounts, the one that waits
/// longest counts.
pub fn last_check(session: &Session, id: Option<&AccountId>) -> Option<String> {
    session
        .accounts
        .iter()
        .filter(|account| id.is_none_or(|id| &account.id == id))
        .filter_map(|account| session.health.mailbox(&account.id)?.last_read())
        .min()
        .map(ago)
}

fn ago(date: DateTime<Utc>) -> String {
    let age = Utc::now() - date;
    if age < TimeDelta::minutes(1) {
        t!("status.just_now").into_owned()
    } else {
        t!("status.ago", time = span(age)).into_owned()
    }
}

pub(super) fn state_words(mailbox: &Mailbox) -> String {
    match &mailbox.state {
        AccountState::Current => mailbox.last_read().map_or_else(
            || t!("health.checked").into_owned(),
            |checked| t!("health.checked_ago", age = ago(checked)).into_owned(),
        ),
        // Nothing is known to be missing; the program was closed or asleep.
        AccountState::CatchingUp { total: 0, .. } => t!("health.checking").into_owned(),
        AccountState::CatchingUp { .. } => t!("health.catching_up").into_owned(),
        AccountState::Waiting { until, .. } => {
            let time = DateLabel::new(*until).time();
            t!("health.waiting", time = time).into_owned()
        }
        AccountState::NotRead {
            since: Some(since), ..
        } => t!("health.not_read", since = DateLabel::new(*since).since()).into_owned(),
        // "Not yet" would sound as if it went on by itself.
        AccountState::NotRead { .. } if mailbox.failure().is_some() => {
            t!("health.not_read_at_all").into_owned()
        }
        AccountState::NotRead { .. } => t!("health.never_read").into_owned(),
    }
}

/// Short facts, the most important one first.
pub(super) fn detail_words(session: &Session, id: &AccountId) -> String {
    let Some(mailbox) = session.health.mailbox(id) else {
        return String::new();
    };
    let held = session.mail.holdings.get(id).copied().unwrap_or_default();
    let mut facts = failure_words(mailbox, session.account(id));
    if matches!(mailbox.state, AccountState::CatchingUp { total: 1.., .. }) {
        facts.push(t!("health.new_first").into_owned());
    }
    if mailbox.is_single {
        facts.push(t!("health.single_connection").into_owned());
    }
    let missing = held.remote.saturating_sub(held.local);
    facts.push(if missing > 0 {
        t!(
            "health.part",
            here = grouped(held.local),
            total = grouped(held.remote)
        )
        .into_owned()
    } else {
        plural("health.messages", held.local)
    });
    if let Some(oldest) = held.oldest {
        let year = DateLabel::new(oldest).year();
        facts.push(t!("health.back_to", year = year).into_owned());
    }
    if session
        .space(id)
        .is_some_and(|space| space.level() == SpaceLevel::Unknown)
    {
        facts.push(t!("health.space_unknown").into_owned());
    }
    let account = session.account(id);
    if account.is_some_and(|it| it.writes_no_results && !it.checks_signatures) {
        facts.push(t!("health.no_sender_checks").into_owned());
    }
    if let Some(checked) = mailbox.spam_last_read() {
        facts.push(t!("health.spam_checked", time = ago(checked)).into_owned());
    }
    if let Some(until) = mailbox.paused_until {
        let time = DateLabel::new(until).moment();
        facts.push(t!("health.paused", time = time).into_owned());
    }
    for refused in mailbox.refused_folders() {
        let mut folders = session.mail.folders.iter();
        let folder = folders
            .find(|folder| &folder.account == id && folder.remote_name == refused)
            .map_or(refused, |folder| &folder.display_name);
        facts.push(t!("health.folder_refused", folder = folder).into_owned());
    }
    facts.join(" · ")
}

/// Why these accounts are not read. Google asks for an app password also where
/// Letter offers only its page.
pub fn reason_words<'a>(
    reason: FailureKind,
    accounts: impl IntoIterator<Item = &'a Account>,
) -> String {
    let mut accounts = accounts.into_iter().peekable();
    let is_page = accounts.peek().is_some()
        && accounts.all(|account| usual_service(account) == SignIn::Google);
    if is_page && reason == FailureKind::AppPasswordNeeded {
        return t!("failure.google_page").into_owned();
    }
    t!(format!("failure.{}", reason.as_str())).into_owned()
}

/// Empty when the server was not asked yet.
pub fn failure_words(mailbox: &Mailbox, account: Option<&Account>) -> Vec<String> {
    if mailbox.failure().is_none() && mailbox.state == NEVER_ASKED {
        return Vec::new();
    }
    let (AccountState::NotRead { reason, .. } | AccountState::Waiting { reason, .. }) =
        &mailbox.state
    else {
        return Vec::new();
    };
    let cause = reason_words(*reason, account);
    // Known causes have their own words. The rest is for bug reports.
    let detail = mailbox
        .failure()
        .filter(|_| *reason == FailureKind::Other)
        .map(|failure| failure.detail.clone());
    [cause].into_iter().chain(detail).collect()
}

/// How many mailboxes were read, and how long ago at worst.
pub fn summary(session: &Session) -> String {
    let (count, age) = parts(session, "status.some_read");
    [Some(count), age]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ")
}

/// `Checking 12 accounts`, while one is being checked.
pub fn checking(session: &Session) -> Option<String> {
    let count = session.health.syncing.len() as u64;
    (count > 0).then(|| plural("sidebar.syncing", count))
}

/// The same in two parts, for a place with two short lines.
pub fn summary_parts(session: &Session) -> (String, Option<String>) {
    parts(session, "status.few_read")
}

fn parts(session: &Session, some_read: &str) -> (String, Option<String>) {
    let total = session.accounts.len() as u64;
    if total == 0 {
        return (t!("status.no_accounts").into_owned(), None);
    }
    if let Some(words) = checking(session) {
        return (words, None);
    }
    let health = session.health.summary();
    let missing = session.health.missing();
    if missing > 0 && health.not_read.is_empty() {
        let left = plural("status.missing", missing);
        return (t!("status.reading_old").into_owned(), Some(left));
    }
    // A decision of the user has mail judged again as well, which is no mail
    // that anybody still waits for.
    if session.attention.judging > 0 && health.not_read.is_empty() {
        return (t!("status.judging").into_owned(), None);
    }
    let read = health.read as u64;
    let count = if read == total {
        plural("status.all_read", total)
    } else {
        let all = if some_read == "status.some_read" {
            plural("status.of_mailboxes", total)
        } else {
            grouped(total)
        };
        t!(some_read, read = grouped(read), total = all).into_owned()
    };
    let Some(oldest) = health.oldest else {
        return (count, None);
    };
    let age = Utc::now() - oldest;
    let age = if age < TimeDelta::minutes(1) {
        t!("status.just_now").into_owned()
    } else if read == 1 {
        t!("status.ago", time = span(age)).into_owned()
    } else {
        t!("status.oldest_short", time = span(age)).into_owned()
    };
    (count, Some(age))
}
