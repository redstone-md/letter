//! An account with invented mail to search in.

use std::cell::Cell;

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::AccountId;
use letter_core::{Arrival, ArrivalSource, Attachment, FactRecord, MessageContent, Place};
use letter_mail::{
    Address, AnalysisRecord, Chip, FolderRole, IncomingMessage, MailStore, MessageId, MessageState,
    ReadStage, SearchQuery, SearchResults,
};

pub const OWNER: &str = "ops@example.com";

pub struct Archive {
    pub store: MailStore,
    pub account: AccountId,
    last_uid: Cell<u32>,
}

impl Archive {
    pub fn new() -> Self {
        Self {
            store: MailStore::in_memory().expect("a store"),
            account: AccountId::from_address(OWNER),
            last_uid: Cell::new(0),
        }
    }

    /// Stores a mail in the inbox.
    pub fn add(&self, mail: &IncomingMessage) -> MessageId {
        self.add_to(FolderRole::Inbox, mail, MessageState::default())
    }

    pub fn add_to(
        &self,
        role: FolderRole,
        mail: &IncomingMessage,
        state: MessageState,
    ) -> MessageId {
        self.add_for(&self.account, role, mail, state)
    }

    pub fn add_for(
        &self,
        account: &AccountId,
        role: FolderRole,
        mail: &IncomingMessage,
        state: MessageState,
    ) -> MessageId {
        let folder = self
            .store
            .save_folder(account, role.as_str(), role.as_str(), role)
            .expect("a folder");
        self.last_uid.set(self.last_uid.get() + 1);
        let state = MessageState {
            uid: Some(self.last_uid.get()),
            ..state
        };
        self.store
            .insert_message(account, folder, mail, state)
            .expect("a stored message")
            .expect("a new message")
    }

    /// The result of an analysis with its type and marks.
    pub fn analyse(&self, id: MessageId, place: Place, facts: &[(&str, &str)]) {
        let records = facts.iter().map(|(kind, value)| FactRecord {
            kind: (*kind).into(),
            value: (*value).into(),
            source: None,
        });
        let record = AnalysisRecord {
            place,
            rule_version: 3,
            records: records.collect(),
        };
        self.store.save_analysis(id, &record).expect("a place");
    }

    /// Answers what was typed.
    pub fn find(&self, typed: &str) -> SearchResults {
        let (query, errors) = SearchQuery::parse(typed, &[]);
        assert!(errors.is_empty(), "{typed}: {errors:?}");
        self.answer(&query)
    }

    pub fn with_chips(&self, chips: impl Into<Vec<Chip>>) -> SearchResults {
        self.answer(&SearchQuery {
            chips: chips.into(),
            ..SearchQuery::default()
        })
    }

    pub fn answer(&self, query: &SearchQuery) -> SearchResults {
        self.store.find(query, 100).expect("an answer")
    }

    /// The subjects of what was found, newest first.
    pub fn subjects(&self, typed: &str) -> Vec<String> {
        subjects(&self.find(typed))
    }
}

pub fn subjects(results: &SearchResults) -> Vec<String> {
    let rows = results.messages.iter();
    rows.map(|row| row.subject.clone()).collect()
}

/// A mail that arrived so many days ago.
pub fn mail(subject: &str, days: i64, body: &str) -> IncomingMessage {
    let arrived = days_ago(days);
    let rfc_id = format!("{}.{days}@host.example", subject.replace(' ', "."));
    IncomingMessage {
        sent_at: arrived,
        arrival: Arrival {
            at: Some(arrived),
            source: ArrivalSource::Received,
            is_uncertain: false,
        },
        body: body.into(),
        html: None,
        content: MessageContent {
            message_id: Some(rfc_id.clone()),
            from: vec![Address::new("Host Nord", "abuse@host.example")],
            to: vec![Address::new("Eva Malá", OWNER)],
            subject: subject.into(),
            ..MessageContent::default()
        },
        rfc_id,
    }
}

pub fn with_file(mut mail: IncomingMessage, name: &str, media_type: &str) -> IncomingMessage {
    mail.content.attachments.push(Attachment {
        name: name.into(),
        size: 2048,
        media_type: media_type.into(),
    });
    mail
}

pub fn headers_only() -> MessageState {
    MessageState {
        stage: ReadStage::Headers,
        ..MessageState::default()
    }
}

pub fn days_ago(days: i64) -> DateTime<Utc> {
    Utc::now() - TimeDelta::days(days)
}
