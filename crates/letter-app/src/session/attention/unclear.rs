use letter_attention::{Place, UnclearGroup, read_records};
use letter_mail::{MailScope, MessageSummary};

use super::{
    super::{
        attention_state::{Unclear, UnclearEntry, UnclearRow},
        start::Start,
    },
    board::BoardReader,
};
use crate::app::triage::Fault;

/// Rows whose reasons are read. The number of all of them is exact anyway.
const READ: usize = 1000;

impl BoardReader {
    pub(super) fn unclear(&self, total: u64) -> Result<Unclear, Fault> {
        let scope = MailScope::Place {
            account: None,
            place: Place::Unclear,
        };
        let messages = self.store.list(&scope, READ)?;
        let is_whole = messages.len() < READ;
        let listed = messages.len() as u64;
        // Newest first: nothing below this row is recent enough.
        let recent = messages
            .iter()
            .take_while(|message| self.start.is_none_or(|start| start.reaches(date(message))));
        let recent = recent.count();
        let mut entries: Vec<UnclearEntry> = Vec::new();
        let (mut kept, mut oldest) = (0, None);
        for message in messages.into_iter().take(recent) {
            let (group, row) = self.unclear_row(message)?;
            if self
                .start
                .is_some_and(|start| !start.keeps_unclear(group.as_ref(), row.at))
            {
                continue;
            }
            kept += 1;
            oldest = Some(row.at);
            let standing = entries
                .iter_mut()
                .find(|entry| group.is_some() && entry.group == group);
            match standing {
                Some(entry) => entry.rows.push(row),
                None => entries.push(UnclearEntry {
                    group,
                    rows: vec![row],
                }),
            }
        }
        // A group of one is that row.
        for entry in &mut entries {
            if entry.rows.len() == 1 {
                entry.group = None;
            }
        }
        let total = match self.start {
            None => total,
            Some(_) if is_whole || recent as u64 != listed => kept,
            // More than was looked at, all of it recent.
            Some(start) => kept + self.unclear_since(start)?.saturating_sub(listed),
        };
        Ok(Unclear {
            total,
            entries,
            oldest,
        })
    }

    fn unclear_since(&self, start: Start) -> Result<u64, Fault> {
        let counts = self.store.place_counts_since(start.unclear_from())?;
        let unclear = counts.iter().find(|count| count.place == Place::Unclear);
        Ok(unclear.map_or(0, |count| count.total))
    }

    fn unclear_row(
        &self,
        message: MessageSummary,
    ) -> Result<(Option<UnclearGroup>, UnclearRow), Fault> {
        let analysis = read_records(&self.store.facts(message.id)?);
        let row = UnclearRow {
            id: message.id,
            at: date(&message),
            is_deleted_elsewhere: self.store.is_lost(message.id)?,
            key: message.key,
            account: message.account,
            who: message.from.display_name().to_owned(),
            address: message.from.email,
            subject: message.subject,
            preview: message.preview,
            is_read: message.state.seen,
            reasons: analysis.reasons,
        };
        Ok((analysis.group, row))
    }
}

pub(super) fn date(message: &MessageSummary) -> chrono::DateTime<chrono::Utc> {
    message.arrival.at.unwrap_or(message.sent_at)
}
