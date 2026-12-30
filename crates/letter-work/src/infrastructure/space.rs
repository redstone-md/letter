//! How full the mailboxes are.

use letter_core::AccountId;
use letter_mail::{MailboxSpace, Usage};
use rusqlite::{Connection, OptionalExtension, Row, params};

use super::columns::Time;
use crate::error::WorkError;

pub(super) fn save(
    work: &Connection,
    account: &AccountId,
    space: &MailboxSpace,
) -> Result<(), WorkError> {
    let (bytes, byte_limit) = numbers(space.bytes);
    let (messages, message_limit) = numbers(space.messages);
    work.prepare_cached(
        "INSERT OR REPLACE INTO mailbox_space(account, measured_at,
             bytes, byte_limit, messages, message_limit)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6)",
    )?
    .execute(params![
        account.as_str(),
        Time(space.measured_at),
        bytes,
        byte_limit,
        messages,
        message_limit
    ])?;
    Ok(())
}

pub(super) fn of(
    work: &Connection,
    account: &AccountId,
) -> Result<Option<MailboxSpace>, WorkError> {
    let mut statement = work.prepare_cached(
        "SELECT measured_at, bytes, byte_limit, messages, message_limit
         FROM mailbox_space WHERE account = ?1",
    )?;
    let space = statement.query_row([account.as_str()], |row| {
        let Time(measured_at) = row.get("measured_at")?;
        Ok(MailboxSpace {
            measured_at,
            bytes: usage(row, "bytes", "byte_limit")?,
            messages: usage(row, "messages", "message_limit")?,
        })
    });
    Ok(space.optional()?)
}

fn numbers(usage: Option<Usage>) -> (Option<i64>, Option<i64>) {
    let number = |value| i64::try_from(value).unwrap_or(i64::MAX);
    (
        usage.map(|usage| number(usage.used)),
        usage.map(|usage| number(usage.limit)),
    )
}

fn usage(row: &Row<'_>, used: &str, limit: &str) -> rusqlite::Result<Option<Usage>> {
    let used: Option<i64> = row.get(used)?;
    let limit: Option<i64> = row.get(limit)?;
    let number = |value| u64::try_from(value).unwrap_or_default();
    Ok(used.zip(limit).map(|(used, limit)| Usage {
        used: number(used),
        limit: number(limit),
    }))
}
