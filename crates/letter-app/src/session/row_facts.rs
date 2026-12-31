//! What the analysis knows about the mails of a list, read with the list.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use letter_attention::{MailKind, OrganisationId, Party, Place, read_records};
use letter_core::FactRecord;
use letter_mail::{Address, MailStore, MessageId};

use super::MailRow;
use crate::{at_hand::AtHand, attention::doubt_symbol, shared::ui::IconName};

/// The part of an analysis that a row shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RowFacts {
    pub kind: MailKind,
    pub organisation: Option<OrganisationId>,
    /// What its sender mostly sends: a sender has one mark in the whole list.
    pub sender: MailKind,
    /// A program sent it, whatever it is about.
    pub is_from_machine: bool,
    /// When a journey or a meeting begins.
    pub begins: Option<DateTime<Utc>>,
    /// What is doubtful about the sender, as Unclear shows it.
    pub doubt: Option<IconName>,
    /// A code or a link that is still good.
    pub at_hand: Option<AtHand>,
    /// The recipients of an own message.
    pub to: Option<String>,
}

/// The rows of these messages. Those that are gone are left out.
pub(super) fn read_rows(store: &MailStore, ids: &[MessageId]) -> anyhow::Result<Vec<MailRow>> {
    let messages = store.rows_of(ids)?;
    let own = messages.iter().filter(|message| message.outgoing);
    let own: Vec<_> = own.map(|message| message.id).collect();
    let mut recipients = store.recipients_of(&own)?;
    let mut records = store.facts_of(ids)?;
    let rows = messages.into_iter().map(|message| {
        let facts = RowFacts {
            to: recipients.remove(&message.id).map(names),
            ..read_facts(
                store,
                message.id,
                message.place,
                &records.remove(&message.id).unwrap_or_default(),
            )
        };
        Ok(MailRow { message, facts })
    });
    rows.collect()
}

fn read_facts(store: &MailStore, id: MessageId, place: Place, records: &[FactRecord]) -> RowFacts {
    let known = read_records(records);
    let Some(facts) = known.facts else {
        return RowFacts::default();
    };
    // One mail whose text cannot be read must not cost the list.
    let at_hand = AtHand::read(store, id, place, &facts).unwrap_or_else(|error| {
        tracing::warn!(%error, "a mail of the list has no code or link at hand");
        None
    });
    let at_hand = at_hand.and_then(|offer| offer.for_row(&facts.sender));
    let begins = facts.appointment.and_then(|event| event.starts);
    RowFacts {
        kind: facts.kind,
        organisation: match facts.sender.party {
            Party::Organisation(id) => Some(id),
            Party::Person(_) => None,
        },
        sender: facts.kind,
        is_from_machine: facts.kind == MailKind::Unknown,
        begins: begins.and_then(|time| time.at),
        doubt: doubt_symbol(&known.reasons),
        at_hand,
        to: None,
    }
}

fn names(recipients: Vec<Address>) -> String {
    let names: Vec<_> = recipients.iter().map(Address::display_name).collect();
    names.join(", ")
}

/// Gives all mails of an organisation the mark of what it mostly sends.
pub(super) fn unify_senders<'a>(rows: impl Iterator<Item = &'a mut RowFacts>) {
    let mut senders: HashMap<OrganisationId, Vec<&mut RowFacts>> = HashMap::new();
    for facts in rows {
        if let Some(id) = &facts.organisation {
            senders.entry(id.clone()).or_default().push(facts);
        }
    }
    for mails in senders.into_values() {
        if let Some(usual) = usual_kind(mails.iter().map(|facts| facts.kind)) {
            for facts in mails {
                facts.sender = usual;
            }
        }
    }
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
