use std::sync::{Arc, Mutex, MutexGuard};

use chrono::{DateTime, Utc};
use letter_accounts::{Account, Credentials, MemorySecretStore, SecretKey, SecretStore};
use letter_core::PortError;
use letter_mail::{
    Address, Draft, Filing, NewOutgoing, OutboxLog, Outgoing, OutgoingId, OutgoingState, Posting,
    SendResult,
};

/// The outbox as `work.db` keeps it, for the time of a test. The rules of the
/// real one are tested in `letter-work`.
#[derive(Default)]
pub struct MemoryOutbox(Mutex<Vec<Outgoing>>);

impl MemoryOutbox {
    fn entries(&self) -> MutexGuard<'_, Vec<Outgoing>> {
        self.0.lock().expect("the entries")
    }

    pub fn get(&self, id: OutgoingId) -> Outgoing {
        let found = self.outgoing(id).expect("a log");
        found.expect("an entry")
    }

    fn change(&self, id: OutgoingId, change: impl FnOnce(&mut Outgoing)) {
        change(find(&mut self.entries(), |mail| mail.id == id).expect("an entry"));
    }

    fn all(&self, is_wanted: impl Fn(&Outgoing) -> bool) -> Vec<Outgoing> {
        let entries = self.entries();
        entries
            .iter()
            .filter(|mail| is_wanted(mail))
            .cloned()
            .collect()
    }
}

fn find(entries: &mut [Outgoing], is_wanted: impl Fn(&Outgoing) -> bool) -> Option<&mut Outgoing> {
    entries.iter_mut().find(|mail| is_wanted(mail))
}

impl OutboxLog for MemoryOutbox {
    fn add(&self, at: DateTime<Utc>, mail: &NewOutgoing) -> Result<OutgoingId, PortError> {
        let mut entries = self.entries();
        let is_out = |known: &Outgoing| {
            mail.draft.is_some()
                && known.content.draft == mail.draft
                && known.state != OutgoingState::Held
        };
        if let Some(known) = find(&mut entries, is_out) {
            return Ok(known.id);
        }
        let id = OutgoingId(i64::try_from(entries.len()).unwrap_or(i64::MAX));
        entries.push(Outgoing {
            id,
            content: mail.clone(),
            state: OutgoingState::Held,
            added_at: at,
            ended_at: None,
            attempts: 0,
            result: None,
            filing: Filing::Waiting,
        });
        Ok(id)
    }

    fn take(&self, now: DateTime<Utc>) -> Result<Option<Outgoing>, PortError> {
        let mut entries = self.entries();
        let is_due =
            |mail: &Outgoing| mail.state == OutgoingState::Held && mail.content.send_after <= now;
        Ok(find(&mut entries, is_due).map(|mail| {
            mail.state = OutgoingState::Sending;
            mail.attempts += 1;
            mail.clone()
        }))
    }

    fn finish(
        &self,
        rfc_id: &str,
        at: DateTime<Utc>,
        result: &SendResult,
        retry_at: DateTime<Utc>,
    ) -> Result<(), PortError> {
        let of_id = |mail: &Outgoing| mail.content.mail.rfc_id == rfc_id;
        for mail in self.entries().iter_mut().filter(|mail| of_id(mail)) {
            mail.ended_at = Some(at);
            mail.result = Some(result.clone());
            mail.state = match result {
                SendResult::Accepted => OutgoingState::Sent,
                SendResult::Refused { .. } => OutgoingState::Failed,
                SendResult::Unclear { .. } => OutgoingState::Unclear,
                SendResult::NotNow { .. } => {
                    mail.content.send_after = retry_at;
                    OutgoingState::Held
                }
            };
        }
        Ok(())
    }

    fn recall(&self, id: OutgoingId) -> Result<Option<Outgoing>, PortError> {
        let mut entries = self.entries();
        let place = entries.iter().position(|mail| {
            mail.id == id && !matches!(mail.state, OutgoingState::Sending | OutgoingState::Sent)
        });
        Ok(place.map(|place| entries.remove(place)))
    }

    fn release(&self, id: OutgoingId, send_after: DateTime<Utc>) -> Result<(), PortError> {
        self.change(id, |mail| {
            mail.state = OutgoingState::Held;
            mail.content.send_after = send_after;
        });
        Ok(())
    }

    fn after_restart(&self, _: DateTime<Utc>) -> Result<Vec<Outgoing>, PortError> {
        Ok(Vec::new())
    }

    fn filed(&self, id: OutgoingId, filing: Filing) -> Result<(), PortError> {
        self.change(id, |mail| mail.filing = filing);
        Ok(())
    }

    fn unfiled(&self) -> Result<Vec<Outgoing>, PortError> {
        Ok(self.all(|mail| mail.state == OutgoingState::Sent && mail.filing == Filing::Waiting))
    }

    fn outgoing(&self, id: OutgoingId) -> Result<Option<Outgoing>, PortError> {
        Ok(self.all(|mail| mail.id == id).pop())
    }

    fn unsent(&self) -> Result<Vec<Outgoing>, PortError> {
        Ok(self.all(|mail| mail.state != OutgoingState::Sent))
    }

    fn sent_since(&self, since: DateTime<Utc>) -> Result<Vec<Outgoing>, PortError> {
        Ok(self.all(|mail| mail.state == OutgoingState::Sent && mail.ended_at >= Some(since)))
    }

    fn next_at(&self) -> Result<Option<DateTime<Utc>>, PortError> {
        let held = self.all(|mail| mail.state == OutgoingState::Held);
        Ok(held.iter().map(|mail| mail.content.send_after).min())
    }
}

pub fn credentials(account: &Account, password: &str) -> Arc<Credentials> {
    let secrets = MemorySecretStore::default();
    secrets
        .set(&SecretKey::account(&account.id), password.into())
        .expect("a secret");
    Arc::new(Credentials::new(Arc::new(secrets), Vec::new()))
}

pub fn draft() -> Draft {
    Draft {
        to: Address::parse_list("ann@example.net"),
        bcc: Address::parse_list("hidden@example.net"),
        subject: "Offer".into(),
        body: "Hello".into(),
        ..Draft::default()
    }
}

pub fn at_once() -> Posting {
    Posting {
        draft: None,
        send_after: Utc::now(),
        follow_up: None,
    }
}
