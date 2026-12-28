//! An account with invented mail, for tests of the store.

use std::{collections::HashMap, sync::Arc};

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::AccountId;
use letter_core::{Alternative, AlternativeKind, Arrival, ArrivalSource, MessageContent, Place};
use letter_mail::{
    Address, AnalysisRecord, FolderId, FolderRole, IncomingMessage, MailScope, MailStore,
    MessageId, MessageState,
};

pub const OWNER: &str = "ops@example.com";

pub struct Mailbox {
    pub account: AccountId,
    pub store: Arc<MailStore>,
}

impl Mailbox {
    pub fn new() -> Self {
        Self::with(MailStore::in_memory().expect("a store"), OWNER)
    }

    pub fn with(store: MailStore, owner: &str) -> Self {
        Self {
            account: AccountId::from_address(owner),
            store: Arc::new(store),
        }
    }

    pub fn folder(&self, role: FolderRole) -> FolderId {
        self.store
            .save_folder(&self.account, role.as_str(), role.as_str(), role)
            .expect("a folder")
    }

    /// `None` when the store knows the message already.
    pub fn receive(&self, folder: FolderId, uid: u32, mail: &IncomingMessage) -> Option<MessageId> {
        let state = MessageState {
            uid: Some(uid),
            ..MessageState::default()
        };
        self.store
            .insert_message(&self.account, folder, mail, state)
            .expect("a stored message")
    }

    pub fn place(&self, id: MessageId, place: Place) {
        let record = AnalysisRecord {
            place,
            rule_version: 1,
            records: Vec::new(),
        };
        self.store
            .save_analysis(id, &record)
            .expect("a stored place");
    }

    /// The server answers for `uids` and has none of them.
    pub fn lose(&self, folder: FolderId, uids: &[u32]) {
        self.store
            .reconcile_flags(folder, uids, &HashMap::new())
            .expect("a comparison");
    }

    pub fn list(&self, scope: MailScope) -> Vec<MessageId> {
        let rows = self.store.list(&scope, 1000).expect("a list");
        rows.into_iter().map(|row| row.id).collect()
    }

    pub fn placed(&self, place: Place) -> Vec<MessageId> {
        self.list(MailScope::Place {
            account: None,
            place,
        })
    }
}

/// A mail that arrived so many minutes ago.
pub fn mail(name: &str, minutes: i64, body: &str) -> IncomingMessage {
    let arrived = minutes_ago(minutes);
    IncomingMessage {
        rfc_id: format!("{name}@host.example"),
        sent_at: arrived,
        arrival: Arrival {
            at: Some(arrived),
            source: ArrivalSource::Received,
            is_uncertain: false,
        },
        body: body.into(),
        html: None,
        content: MessageContent {
            message_id: Some(format!("{name}@host.example")),
            from: vec![Address::new("Host Nord", "abuse@host.example")],
            to: vec![Address::new("", OWNER)],
            subject: name.into(),
            alternatives: vec![Alternative::whole(AlternativeKind::Plain, body)],
            ..MessageContent::default()
        },
    }
}

pub fn minutes_ago(minutes: i64) -> DateTime<Utc> {
    Utc::now() - TimeDelta::minutes(minutes)
}
