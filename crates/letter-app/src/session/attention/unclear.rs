use letter_attention::{Place, UnclearGroup, read_records};
use letter_mail::{MailScope, MessageSummary};

use super::{
    super::attention_state::{Unclear, UnclearEntry, UnclearRow},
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
        let oldest = messages.last().map(date);
        let mut entries: Vec<UnclearEntry> = Vec::new();
        for message in messages {
            let (group, row) = self.unclear_row(message)?;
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
        Ok(Unclear {
            total,
            entries,
            oldest,
        })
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
