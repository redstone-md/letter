//! Letters that went out or did not, and programs that read mail.

use letter_core::AccessLog;
use letter_mail::{OutboxLog, Outgoing, OutgoingState, SendResult};
use rust_i18n::t;

use super::{Extent, JournalReader};
use crate::{
    journal::entry::{By, Entry, Fate, Inside, Name},
    shared::{calendar::start_of, plural::plural},
};

impl JournalReader {
    pub(super) fn letters(&self, extent: &Extent) -> anyhow::Result<Vec<Entry>> {
        let since = extent.since();
        let mut letters = OutboxLog::unsent(self.work.as_ref())?;
        letters.extend(self.work.sent_since(since)?);
        let entries = letters.into_iter().filter_map(letter);
        let entries = entries.filter(|entry| entry.at >= since).collect();
        Ok(Self::held(extent, entries))
    }

    pub(super) fn programs(&self, extent: &Extent) -> anyhow::Result<Vec<Entry>> {
        let days = AccessLog::since(self.work.as_ref(), extent.first_day())?;
        let entries = days.into_iter().map(|day| Entry {
            name: Name::Program(day.program.clone(), day.day),
            by: By::Programs,
            at: start_of(day.day),
            is_day: true,
            title: t!("journal.read").into_owned(),
            count: plural("list.of_mail", day.total.mails.into()),
            detail: match day.total.searches {
                0 => day.program,
                searches => format!(
                    "{}, {}",
                    day.program,
                    plural("programs.searches", searches.into())
                ),
            },
            accounts: day.total.accounts.into_iter().collect(),
            inside: Inside::Nothing,
            fate: Fate::Settled,
            has_trouble: false,
            mails: day.total.mails.into(),
        });
        Ok(Self::held(extent, entries.collect()))
    }
}

/// `None` for what still waits for its time.
fn letter(letter: Outgoing) -> Option<Entry> {
    let title = match letter.state {
        OutgoingState::Failed | OutgoingState::Asking => t!("journal.not_sent"),
        OutgoingState::Unclear => t!("journal.sent_unclear"),
        OutgoingState::Sent if letter.attempts > 1 => t!("journal.sent_again"),
        OutgoingState::Sent => t!("journal.sent"),
        _ => return None,
    };
    let locked = t!("journal.keys_locked");
    let reason = match &letter.result {
        Some(SendResult::KeysLocked) => locked.as_ref(),
        Some(
            SendResult::NotNow { reason }
            | SendResult::Refused { reason, .. }
            | SendResult::Unclear { reason },
        ) => reason.as_str(),
        _ => "",
    };
    let subject = letter.content.mail.subject.trim();
    let subject = if subject.is_empty() {
        t!("mail.no_subject").into_owned()
    } else {
        subject.to_owned()
    };
    let parts = [subject.as_str(), reason].into_iter();
    let parts: Vec<_> = parts.filter(|part| !part.is_empty()).collect();
    Some(Entry {
        name: Name::Outgoing(letter.id),
        by: By::You,
        at: letter.ended_at.unwrap_or(letter.added_at),
        is_day: false,
        title: title.into_owned(),
        count: letter.content.mail.recipients.join(", "),
        detail: parts.join(". "),
        accounts: vec![letter.content.account],
        inside: Inside::Nothing,
        fate: Fate::Settled,
        has_trouble: letter.state != OutgoingState::Sent,
        mails: 1,
    })
}
