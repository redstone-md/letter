use chrono::NaiveDate;
use letter_mail::{MessageId, MessageSummary};

use crate::shared::dates::DateLabel;

/// A line of the list. All lines are equally high, which keeps the list
/// virtual.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// The day of the messages below.
    Day(String),
    /// The position of a message or of a chat.
    Row(usize),
    /// The list ends here although there is more mail.
    Cut,
    /// The position of a draft that is on this computer only.
    Draft(usize),
    /// Unread mail from before the start date, which has a list of its own.
    Older(u64),
}

/// One line for each of `count` rows.
pub fn plain(count: usize) -> Vec<Entry> {
    (0..count).map(Entry::Row).collect()
}

/// Puts a heading above each day.
pub fn by_day(messages: &[MessageSummary]) -> Vec<Entry> {
    let mut entries = Vec::with_capacity(messages.len() + 16);
    let mut shown: Option<NaiveDate> = None;
    for (index, message) in messages.iter().enumerate() {
        let date = DateLabel::new(message.arrival.at.unwrap_or(message.sent_at));
        if shown != Some(date.date()) {
            shown = Some(date.date());
            entries.push(Entry::Day(date.day_heading()));
        }
        entries.push(Entry::Row(index));
    }
    entries
}

/// The line on which a message stands.
pub fn line_of(id: MessageId, messages: &[MessageSummary], entries: &[Entry]) -> Option<usize> {
    let position = messages.iter().position(|message| message.id == id)?;
    entries
        .iter()
        .position(|entry| *entry == Entry::Row(position))
}
