use std::collections::HashSet;

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{Facts, Place, Relation, read_records};
use letter_mail::{MailScope, MessageSummary};

use super::{
    super::attention_state::{CaseRow, People, PersonRow},
    board::BoardReader,
    unclear::date,
};
use crate::app::triage::Fault;

/// Older unread mail is found in Mail; nobody waits for it here.
const REACH: TimeDelta = TimeDelta::days(14);
const READ: usize = 2000;

impl BoardReader {
    /// Reading ends "new". What was read yesterday and not answered comes back
    /// for one day (section 5.9). Whether a mail was really read is only known
    /// from its mark. What belongs to an open case stands there already; other
    /// mail of the same person is named here as well.
    pub(super) fn people(
        &self,
        now: DateTime<Utc>,
        yesterday: DateTime<Utc>,
        midnight: DateTime<Utc>,
        cases: &[CaseRow],
    ) -> Result<People, Fault> {
        let scope = MailScope::Place {
            account: None,
            place: Place::Ordinary,
        };
        let since = now - REACH;
        let in_cases: HashSet<_> = cases.iter().flat_map(|case| &case.keys).collect();
        let mut conversations = HashSet::new();
        let mut people = People::default();
        let is_new = |message: &MessageSummary| !message.state.seen;
        let mut recent = self.store.list(&scope, READ)?;
        recent.retain(|message| {
            let at = date(message);
            at >= since
                && !in_cases.contains(&message.key)
                && (is_new(message) || (yesterday..midnight).contains(&at))
        });
        let ids: Vec<_> = recent.iter().map(|message| message.id).collect();
        let mut known = self.store.facts_of(&ids)?;
        for message in recent {
            let (at, is_new) = (date(&message), is_new(&message));
            let records = known.remove(&message.id).unwrap_or_default();
            let facts = read_records(&records).facts;
            if !facts.is_some_and(|facts| is_from_known_person(&facts)) {
                continue;
            }
            let conversation = (message.account.clone(), message.thread_key.clone());
            let is_first = conversations.insert(conversation);
            if !is_new && (!is_first || self.store.last_exchange(message.id)?.written > Some(at)) {
                continue;
            }
            let row = PersonRow {
                id: message.id,
                key: message.key,
                account: message.account,
                who: message.from.display_name().to_owned(),
                address: message.from.email.to_lowercase(),
                mails: 1,
                subject: message.subject,
                at,
            };
            let rows = if is_new {
                &mut people.new
            } else {
                &mut people.not_answered
            };
            // The newest comes first, and opens.
            match rows.iter_mut().find(|known| known.address == row.address) {
                Some(known) => known.mails += 1,
                None => rows.push(row),
            }
        }
        Ok(people)
    }
}

fn is_from_known_person(facts: &Facts) -> bool {
    matches!(facts.sender.relation, Relation::KnownPerson { .. })
        && facts.is_addressed_to_me
        && !facts.is_bulk
        && facts.text.automatic.is_none()
}
