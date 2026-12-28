//! What the analysis knows about the mails of a list, read with the list.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use letter_attention::{MailKind, read_records};
use letter_mail::{MailStore, MessageId, MessageSummary};

/// The part of an analysis that a row shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RowFacts {
    pub kind: MailKind,
    /// When a journey or a meeting begins.
    pub begins: Option<DateTime<Utc>>,
}

pub(super) fn read_facts(
    store: &MailStore,
    rows: &[MessageSummary],
) -> anyhow::Result<HashMap<MessageId, RowFacts>> {
    let mut known = HashMap::new();
    let ids: Vec<MessageId> = rows.iter().map(|row| row.id).collect();
    for (id, records) in store.facts_of(&ids)? {
        let Some(facts) = read_records(&records).facts else {
            continue;
        };
        let begins = facts.appointment.and_then(|event| event.starts);
        let facts = RowFacts {
            kind: facts.kind,
            begins: begins.and_then(|time| time.at),
        };
        known.insert(id, facts);
    }
    Ok(known)
}
