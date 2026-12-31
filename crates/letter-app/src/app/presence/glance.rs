//! What the window knows and the stores do not.

use chrono::{DateTime, TimeDelta, Utc};
use gpui::AsyncApp;
use letter_attention::UnclearGroup;
use letter_mail::{AccountState, FailureKind};

use super::{
    herald::Herald,
    look::Glance,
    plan::{Counts, Line, NotRead},
    reading::{OnScreen, Reading},
    words::Words,
};
use crate::{
    accounts::failure_words,
    attention::group_words,
    session::{
        Session,
        attention_state::{Board, UnclearEntry},
    },
};

/// Mailboxes that do not answer must not hold back an alert any longer.
const WAKING: TimeDelta = TimeDelta::minutes(2);
/// Lines of Unclear that a digest names.
const NAMED: usize = 3;

impl Herald {
    /// What the window knows at this moment, and how things are called.
    pub(super) fn glance(&mut self, now: DateTime<Utc>, cx: &mut AsyncApp) -> (Glance, Words) {
        let (mut glance, words, open) = cx.update(|cx| {
            let is_active = cx.active_window().is_some();
            let session = self.session.read(cx);
            let is_waking =
                now - self.resumed_at < WAKING && !was_read_since(session, self.resumed_at);
            let glance = Glance {
                now,
                settings: session.settings.notifications.clone(),
                counts: digest_counts(session),
                not_read: accounts_not_read(session),
                attended: Vec::new(),
                attended_from: now,
                resumed_at: self.resumed_at,
                is_waking,
            };
            let open = is_active.then(|| on_screen(session)).flatten();
            (glance, words(session, now), open)
        });
        self.reading = Reading::follow(self.reading.take(), open);
        if let Some((keys, from)) = self.reading.as_ref().and_then(Reading::attended) {
            glance.attended = keys;
            glance.attended_from = from;
        }
        (glance, words)
    }
}

/// Accounts whose silence means nothing. One that was never asked, such as
/// before the first connection, is not among them.
pub(super) fn accounts_not_read(session: &Session) -> Vec<NotRead> {
    let accounts = session.accounts.iter().filter_map(|account| {
        let mailbox = session.health.mailbox(&account.id)?;
        let AccountState::NotRead { since, reason } = mailbox.state else {
            return None;
        };
        let first_failure = mailbox.folders.iter().filter_map(|it| it.failing_since);
        let since = since.or(first_failure.min());
        (since.is_some() || mailbox.failure().is_some()).then(|| NotRead {
            account: account.id.clone(),
            address: account.address.clone(),
            since,
            reason: failure_words(mailbox, Some(account)).join(", "),
            needs_user: reason.needs_user(),
            is_disk_full: reason == FailureKind::DiskFull,
        })
    });
    accounts.collect()
}

/// Whether every mailbox answered, well or badly.
pub(super) fn was_read_since(session: &Session, since: DateTime<Utc>) -> bool {
    session.accounts.iter().all(|account| {
        session.health.mailbox(&account.id).is_none_or(|mailbox| {
            let is_syncing = session.health.syncing.contains(&account.id);
            let has_answered = mailbox.last_read().is_some_and(|read| read >= since);
            let is_unknown = mailbox.last_read().is_none();
            let has_failed = mailbox.failure().is_some();
            !is_syncing && (has_answered || has_failed || is_unknown)
        })
    })
}

/// `None` until the board was read.
pub(super) fn digest_counts(session: &Session) -> Option<Counts> {
    let attention = &session.attention;
    let needs_me = attention.fresh_cases().count();
    attention
        .is_read
        .then(|| counts(&attention.board, count(needs_me)))
}

fn count(number: usize) -> u64 {
    u64::try_from(number).unwrap_or(u64::MAX)
}

pub(super) fn counts(board: &Board, needs_me: u64) -> Counts {
    let newcomers = board.unclear.entries.iter().filter(|entry| {
        matches!(
            entry.group,
            Some(
                UnclearGroup::NewPeople
                    | UnclearGroup::NewServices
                    | UnclearGroup::BulkMail
                    | UnclearGroup::UrgentBulk
            )
        )
    });
    let named = board.unclear.entries.iter().take(NAMED);
    let shown = count(named.clone().map(|entry| entry.rows.len()).sum());
    Counts {
        needs_me,
        unclear: board.unclear.total,
        newcomers: count(newcomers.map(|entry| entry.rows.len()).sum()),
        later: count(board.later.iter().filter(|row| row.is_due_today).count()),
        not_answered: board.people.not_answered.iter().map(|row| row.mails).sum(),
        vanishing: 0,
        named: named.map(line).collect(),
        unnamed: board.unclear.total.saturating_sub(shown),
    }
}

/// A number alone tells nobody whether it can wait.
fn line(entry: &UnclearEntry) -> Line {
    let (who, title) = group_words(entry).unwrap_or_else(|| {
        let row = entry.rows.first();
        row.map_or_else(Default::default, |row| {
            (row.who.clone(), row.subject.clone())
        })
    });
    Line {
        who,
        title,
        sentence: None,
        account: None,
        case: None,
    }
}

/// The mail the user opened. The page Unclear shows one by itself, also when
/// nobody is there, so what stands on it does not count.
pub(super) fn on_screen(session: &Session) -> Option<OnScreen> {
    if !session.page.is_ground() {
        return None;
    }
    let messages = session.open_messages();
    let (conversation, visible) = if session.is_messenger() {
        let chat = &session.mail.open_chat.as_ref()?.chat;
        let name = format!("{}/{}", chat.account.as_str(), chat.key);
        // A chat shows its end.
        (name, &messages[messages.len().saturating_sub(1)..])
    } else if session.mail.is_reading {
        (messages.first()?.key.to_string(), messages)
    } else {
        return None;
    };
    Some(OnScreen {
        conversation,
        keys: visible.iter().map(|message| message.key.clone()).collect(),
    })
}

pub(super) fn words(session: &Session, now: DateTime<Utc>) -> Words {
    let name = |account: &letter_accounts::Account| {
        let stamp = account.stamp.short_name().to_owned();
        (account.id.clone(), stamp)
    };
    Words {
        hides_content: session.settings.notifications.hide_content,
        accounts: session.accounts.iter().map(name).collect(),
        now,
    }
}
