use std::collections::HashSet;

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{Facts, Place, Relation, read_records};
use letter_mail::{MailScope, MessageSummary};

use super::{
    super::attention_state::{People, PersonRow},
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
    /// from its mark.
    pub(super) fn people(
        &self,
        now: DateTime<Utc>,
        yesterday: DateTime<Utc>,
        midnight: DateTime<Utc>,
    ) -> Result<People, Fault> {
        let scope = MailScope::Place {
            account: None,
            place: Place::Ordinary,
        };
        let since = now - REACH;
        let mut conversations = HashSet::new();
        let mut people = People::default();
        for message in self.store.list(&scope, READ)? {
            let at = date(&message);
            if at < since {
                break;
            }
            let is_new = !message.state.seen;
            let is_left = !is_new && (yesterday..midnight).contains(&at);
            if !is_new && !is_left {
                continue;
            }
            let facts = read_records(&self.store.facts(message.id)?).facts;
            if !facts.is_some_and(|facts| is_from_known_person(&facts)) {
                continue;
            }
            let conversation = (message.account.clone(), message.thread_key.clone());
            if !conversations.insert(conversation) || (is_left && self.is_answered(&message, at)?) {
                continue;
            }
            let row = PersonRow {
                id: message.id,
                key: message.key,
                account: message.account,
                who: message.from.display_name().to_owned(),
                subject: message.subject,
                at,
            };
            if is_new {
                people.new.push(row);
            } else {
                people.not_answered.push(row);
            }
        }
        Ok(people)
    }

    fn is_answered(&self, message: &MessageSummary, at: DateTime<Utc>) -> Result<bool, Fault> {
        let thread = self.store.thread(&message.account, &message.thread_key)?;
        Ok(thread
            .iter()
            .any(|other| other.outgoing && other.sent_at > at))
    }
}

fn is_from_known_person(facts: &Facts) -> bool {
    matches!(facts.sender.relation, Relation::KnownPerson { .. })
        && facts.is_addressed_to_me
        && !facts.is_bulk
        && facts.text.automatic.is_none()
}
