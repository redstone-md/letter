use chrono::{DateTime, Datelike, Days, Local, NaiveDate, TimeDelta, Utc, Weekday};
use letter_attention::{Ledger, Return, ReturnItem, Returns, What, read_records};
use letter_mail::{FolderRole, MailScope, MessageSummary};

use super::{
    super::attention_state::{AskedRow, LaterRow},
    board::{BoardReader, start_of},
};
use crate::app::triage::Fault;

/// A question may stay without an answer for so many working days.
const PATIENCE: u32 = 3;
/// Nobody expects an answer to older questions any more.
const REACH: TimeDelta = TimeDelta::days(30);
const READ: usize = 500;

impl BoardReader {
    pub(super) fn later(&self, today: NaiveDate) -> Result<Vec<LaterRow>, Fault> {
        let waiting = self.work.waiting()?.into_iter();
        let rows = waiting.map(|item| self.later_row(item, today));
        Ok(rows
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .flatten()
            .collect())
    }

    fn later_row(&self, away: Return, today: NaiveDate) -> Result<Option<LaterRow>, Fault> {
        let content = away.content;
        let (who, title, account, message) = match &content.item {
            ReturnItem::Case(id) => {
                let Some(case) = self.work.case(*id)? else {
                    return Ok(None);
                };
                let mut message = None;
                for key in case.messages.iter().rev() {
                    message = message.or(self.here(key)?);
                }
                let content = case.content;
                (content.who, content.title, Some(content.account), message)
            }
            ReturnItem::Mail(key) => match self.here(key)? {
                Some(id) => {
                    let message = self.store.message(id)?;
                    let who = message.from.display_name().to_owned();
                    (who, message.subject, Some(message.account), Some(id))
                }
                // Not read yet after `mail.db` was built anew; it still waits.
                None => (
                    String::new(),
                    String::new(),
                    Some(key.account().clone()),
                    None,
                ),
            },
        };
        Ok(Some(LaterRow {
            item: content.item,
            who,
            title,
            account,
            message,
            until: content.due,
            until_answer: content.until_answer,
            is_due_today: content.due.with_timezone(&Local).date_naive() <= today,
            put_away_at: away.put_away_at,
            note: content.note,
        }))
    }

    /// Own questions that nobody answered and that wait nowhere else.
    pub(super) fn asked(
        &self,
        now: DateTime<Utc>,
        today: NaiveDate,
    ) -> Result<Vec<AskedRow>, Fault> {
        let scope = MailScope::Role {
            account: None,
            role: FolderRole::Sent,
        };
        let (oldest, newest) = (now - REACH, start_of(working_days_before(today, PATIENCE)));
        let mut rows = Vec::new();
        for message in self.store.list(&scope, READ)? {
            if message.sent_at < oldest {
                break;
            }
            if message.sent_at < newest && self.is_open_question(&message)? {
                let to = self.store.message(message.id)?.recipients;
                rows.push(AskedRow {
                    id: message.id,
                    key: message.key,
                    account: message.account,
                    to: to
                        .first()
                        .map_or_else(String::new, |to| to.display_name().to_owned()),
                    subject: message.subject,
                    at: message.sent_at,
                });
            }
        }
        Ok(rows)
    }

    fn is_open_question(&self, message: &MessageSummary) -> Result<bool, Fault> {
        let facts = read_records(&self.store.facts(message.id)?).facts;
        let asks = facts.is_some_and(|facts| {
            let mut findings = facts.text.findings.iter();
            findings.any(|finding| finding.counts && finding.what == What::Question)
        });
        if !asks || self.work.case_of(&message.key)?.is_some() {
            return Ok(false);
        }
        let thread = self.store.thread(&message.account, &message.thread_key)?;
        for other in thread {
            let is_away = self.work.of(&ReturnItem::Mail(other.key))?.is_some();
            // A later own mail in the thread speaks for itself.
            if is_away || (other.id != message.id && other.sent_at >= message.sent_at) {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

fn working_days_before(day: NaiveDate, count: u32) -> NaiveDate {
    let mut day = day;
    let mut left = count;
    while left > 0 {
        day = day.checked_sub_days(Days::new(1)).unwrap_or(day);
        if !matches!(day.weekday(), Weekday::Sat | Weekday::Sun) {
            left -= 1;
        }
    }
    day
}
