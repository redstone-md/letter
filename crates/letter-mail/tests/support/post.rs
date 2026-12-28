use std::sync::Arc;

use chrono::Utc;
use letter_accounts::{Account, Credentials, MemorySecretStore, SecretKey, SecretStore};
use letter_mail::{Address, Draft, OutboxLog, Outgoing, OutgoingId, Posting};
use letter_work::WorkStore;

pub fn outbox() -> Arc<WorkStore> {
    Arc::new(WorkStore::in_memory().expect("a store"))
}

pub fn entry(log: &WorkStore, id: OutgoingId) -> Outgoing {
    let found = log.outgoing(id).expect("a log");
    found.expect("an entry")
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
