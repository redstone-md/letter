//! What the analysis knows about the mails of a list, read with the list.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use letter_attention::{MailKind, OrganisationId, Party, read_records};
use letter_mail::{MailStore, MessageId, MessageSummary};

use crate::{attention::doubt_symbol, shared::ui::IconName};

/// The part of an analysis that a row shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RowFacts {
    pub kind: MailKind,
    /// What its sender mostly sends: a sender has one mark in the whole list.
    pub sender: MailKind,
    /// When a journey or a meeting begins.
    pub begins: Option<DateTime<Utc>>,
    /// What is doubtful about the sender, as Unclear shows it.
    pub doubt: Option<IconName>,
}

pub(super) fn read_facts(
    store: &MailStore,
    rows: &[MessageSummary],
) -> anyhow::Result<HashMap<MessageId, RowFacts>> {
    let mut known = HashMap::new();
    let mut senders: HashMap<OrganisationId, Vec<(MessageId, MailKind)>> = HashMap::new();
    let ids: Vec<MessageId> = rows.iter().map(|row| row.id).collect();
    for (id, records) in store.facts_of(&ids)? {
        let known_so_far = read_records(&records);
        let Some(facts) = known_so_far.facts else {
            continue;
        };
        let party = match facts.sender.party {
            Party::Organisation(id) => Some(id),
            Party::Person(_) => None,
        };
        let begins = facts.appointment.and_then(|event| event.starts);
        let facts = RowFacts {
            kind: facts.kind,
            sender: facts.kind,
            begins: begins.and_then(|time| time.at),
            doubt: doubt_symbol(&known_so_far.reasons),
        };
        if let Some(party) = party {
            senders.entry(party).or_default().push((id, facts.kind));
        }
        known.insert(id, facts);
    }
    for mails in senders.into_values() {
        let Some(usual) = usual_kind(mails.iter().map(|(_, kind)| *kind)) else {
            continue;
        };
        for (id, _) in mails {
            if let Some(facts) = known.get_mut(&id) {
                facts.sender = usual;
            }
        }
    }
    Ok(known)
}

/// The kind that most mails of an organisation are of, when it is known.
fn usual_kind(kinds: impl Iterator<Item = MailKind>) -> Option<MailKind> {
    let mut counts: Vec<(MailKind, usize)> = Vec::new();
    for kind in kinds.filter(|kind| !matches!(kind, MailKind::Person | MailKind::Unknown)) {
        match counts.iter_mut().find(|(known, _)| *known == kind) {
            Some((_, count)) => *count += 1,
            None => counts.push((kind, 1)),
        }
    }
    counts
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(kind, _)| kind)
}
