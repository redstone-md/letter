//! What the window knows and the stores do not.

use chrono::{DateTime, Utc};
use letter_attention::{MessageKey, UnclearGroup};
use letter_mail::AccountState;

use super::{
    plan::{Counts, NotRead},
    words::Words,
};
use crate::{
    accounts::failure_words,
    session::{Page, Session},
};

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
            reason: failure_words(mailbox).join(", "),
            needs_user: reason.needs_user(),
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
    attention.is_read.then(|| {
        let board = &attention.board;
        let count = |number: usize| u64::try_from(number).unwrap_or(u64::MAX);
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
        Counts {
            needs_me: count(board.needs_me.len()),
            unclear: board.unclear.total,
            newcomers: count(newcomers.map(|entry| entry.rows.len()).sum()),
            later: count(board.later.iter().filter(|row| row.is_due_today).count()),
            not_answered: count(board.people.not_answered.len()),
            vanishing: 0,
        }
    })
}

/// The mail the user has before his eyes.
pub(super) fn on_screen(session: &Session) -> Vec<MessageKey> {
    let messages = session.open_messages();
    let visible = match session.page {
        // A chat shows its end.
        Page::Mail if session.is_messenger() => &messages[messages.len().saturating_sub(1)..],
        Page::Mail if session.mail.is_reading => messages,
        _ => &[],
    };
    visible.iter().map(|message| message.key.clone()).collect()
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
