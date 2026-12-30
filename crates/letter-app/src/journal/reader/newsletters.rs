//! Newsletters that the user wanted to leave.

use letter_mail::{Unsubscribe, UnsubscribeLog, UnsubscribeState};
use rust_i18n::t;

use super::{Extent, JournalReader};
use crate::{
    journal::entry::{By, Entry, Fate, Inside, Name},
    session::writing::{is_left, wish_words},
};

impl JournalReader {
    pub(super) fn newsletters_left(&self, extent: &Extent) -> anyhow::Result<Vec<Entry>> {
        let since = extent.since();
        let wishes = UnsubscribeLog::wishes(self.work.as_ref())?.into_iter();
        let entries = wishes.map(entry).filter(|entry| entry.at >= since);
        Ok(Self::held(extent, entries.collect()))
    }
}

fn entry(wish: Unsubscribe) -> Entry {
    let is_over = wish.state == UnsubscribeState::Ended;
    Entry {
        name: Name::Newsletter(wish.id),
        by: By::You,
        at: wish.ended_at.unwrap_or(wish.added_at),
        is_day: false,
        title: t!("newsletters.leave").into_owned(),
        count: wish.content.sender.clone(),
        detail: wish_words(&wish),
        has_trouble: is_over && !is_left(&wish),
        accounts: vec![wish.content.newsletter.account.clone()],
        inside: Inside::Nothing,
        // The request cannot come back; its quiet has a line of its own.
        fate: Fate::Final,
        mails: 1,
    }
}
