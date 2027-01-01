//! Places and analysis, through the public store API.

use chrono::{TimeDelta, Utc};
use letter_accounts::AccountId;
use letter_core::{FactRecord, Place, PortError, SourceRange, TextPart};
use letter_mail::{
    AnalysisRecord, AnalysisState, FolderId, FolderRole, Intake, ListCursor, MailScope, MailStore,
    MessageId, MessageState, MimeParser, Origin, PendingMessage, Placer, ReadStage,
};
use std::{
    error::Error,
    sync::{Arc, Mutex},
};

struct Mailbox {
    account: AccountId,
    store: Arc<MailStore>,
    inbox: FolderId,
    archive: FolderId,
}

impl Mailbox {
    fn new() -> Self {
        let store = MailStore::in_memory().expect("a store");
        let account = AccountId::from_address("ops@example.com");
        let folder = |name: &str, role| {
            store
                .save_folder(&account, name, name, role)
                .expect("a folder")
        };
        Self {
            inbox: folder("INBOX", FolderRole::Inbox),
            archive: folder("Archive", FolderRole::Archive),
            store: Arc::new(store),
            account,
        }
    }

    fn receive(&self, folder: FolderId, uid: u32, subject: &str, stage: ReadStage) -> MessageId {
        let raw = format!(
            "From: abuse@host.example\r\nMessage-ID: <{subject}@host.example>\r\n\
             Subject: {subject}\r\n\r\nPlease answer."
        );
        let date = Utc::now() - TimeDelta::hours(1);
        let message = MimeParser
            .parse(raw.as_bytes(), Some(date), stage)
            .expect("a message");
        let state = MessageState {
            uid: Some(uid),
            stage,
            ..MessageState::default()
        };
        self.store
            .insert_message(&self.account, folder, &message, state)
            .expect("a stored message")
            .expect("a new message")
    }

    fn list(&self, place: Place) -> Vec<MessageId> {
        let scope = MailScope::Place {
            account: None,
            place,
        };
        let rows = self.store.list(&scope, 10).expect("a list");
        rows.into_iter().map(|row| row.id).collect()
    }
}

/// Raises every message, except one that breaks the rules.
struct Rules;

impl Intake for Rules {
    fn rule_version(&self) -> u32 {
        2
    }

    fn pending(&self, message: &PendingMessage, _: Origin) -> Result<AnalysisRecord, PortError> {
        assert_ne!(message.content.subject, "poison", "a broken rule");
        Ok(AnalysisRecord {
            place: Place::NeedsMe,
            rule_version: 2,
            records: vec![FactRecord {
                kind: "reason".into(),
                value: "{}".into(),
                source: Some(SourceRange {
                    part: TextPart::Plain,
                    start: 0,
                    end: 6,
                }),
            }],
        })
    }
}

#[test]
fn a_message_waits_in_unclear_and_a_broken_analysis_leaves_it_there() {
    let mailbox = Mailbox::new();
    let store = &mailbox.store;
    let ticket = mailbox.receive(mailbox.inbox, 1, "ticket", ReadStage::Complete);
    let poison = mailbox.receive(mailbox.inbox, 2, "poison", ReadStage::Complete);
    assert_eq!(mailbox.list(Place::Unclear).len(), 2);
    assert_eq!(store.waiting(10).expect("a list").len(), 2);

    let placer = Placer::new(store.clone(), Arc::new(Rules));
    assert_eq!(placer.place(ticket, Origin::New).ok(), Some(Place::NeedsMe));
    assert_eq!(placer.place(poison, Origin::New).ok(), Some(Place::Unclear));

    assert_eq!(mailbox.list(Place::NeedsMe), [ticket]);
    assert_eq!(mailbox.list(Place::Unclear), [poison]);
    assert_eq!(store.facts(ticket).expect("facts")[0].kind, "reason");
    assert_eq!(
        store.analysis_state(poison).ok(),
        Some(AnalysisState::Failed)
    );
    // It does not come back at every start, but newer rules try it again.
    assert!(store.waiting(10).expect("a list").is_empty());
    let since = Utc::now() - TimeDelta::days(1);
    assert_eq!(store.outdated(2, since, 10).ok(), Some(Vec::new()));
    assert_eq!(
        store.outdated(3, since, 10).ok(),
        Some(vec![poison, ticket])
    );
    assert_eq!(
        [2, 3].map(|rules| store.outdated_count(rules, since).ok()),
        [Some(0), Some(2)]
    );
    assert_eq!(
        store
            .outdated_count(3, Utc::now() + TimeDelta::days(1))
            .ok(),
        Some(0)
    );
}

#[test]
fn copies_in_two_folders_are_one_message_with_one_place() {
    let mailbox = Mailbox::new();
    let store = &mailbox.store;
    let first = mailbox.receive(mailbox.inbox, 1, "ticket", ReadStage::Complete);
    let copy = mailbox.receive(mailbox.archive, 1, "ticket", ReadStage::Complete);

    Placer::new(store.clone(), Arc::new(Rules))
        .place(copy, Origin::New)
        .expect("a place");

    let key = store.message(first).expect("a message").key;
    assert_eq!(store.ids_of(&key).ok(), Some(vec![first, copy]));
    assert_eq!(mailbox.list(Place::NeedsMe), [first]);
    assert_eq!(store.facts(first).expect("facts").len(), 1);
    let counts = store.place_counts(None).expect("counts");
    assert_eq!(counts.iter().map(|count| count.total).sum::<u64>(), 1);
}

#[test]
fn text_that_arrives_later_asks_for_a_new_analysis() {
    let mailbox = Mailbox::new();
    let store = &mailbox.store;
    let id = mailbox.receive(mailbox.inbox, 7, "ticket", ReadStage::Headers);
    Placer::new(store.clone(), Arc::new(Rules))
        .place(id, Origin::New)
        .expect("a place");
    assert_eq!(store.without_text(mailbox.inbox, 10).ok(), Some(vec![7]));

    let raw =
        b"From: abuse@host.example\r\nMessage-ID: <ticket@host.example>\r\n\r\nWithin 24 hours.";
    let whole = MimeParser
        .parse(raw, None, ReadStage::Complete)
        .expect("a message");
    store
        .fill_message(id, &whole, ReadStage::Complete)
        .expect("a filled message");

    let message = store.message(id).expect("a message");
    assert_eq!(message.body, "Within 24 hours.");
    assert_eq!(message.place, Place::NeedsMe);
    assert_eq!(store.waiting(10).ok(), Some(vec![id]));
    assert!(store.content(id).expect("content").gaps.is_empty());
}

#[test]
fn pages_neither_repeat_nor_skip_messages_of_the_same_second() {
    let mailbox = Mailbox::new();
    for uid in 1..=5 {
        mailbox.receive(
            mailbox.inbox,
            uid,
            &format!("mail-{uid}"),
            ReadStage::Complete,
        );
    }
    let scope = MailScope::Folder(mailbox.inbox);

    let mut seen = Vec::new();
    let mut cursor = None;
    loop {
        let page = mailbox.store.list_below(&scope, cursor, 2).expect("a page");
        let Some(last) = page.last() else { break };
        cursor = Some(ListCursor::below(last));
        seen.extend(page.iter().map(|row| row.id));
    }

    let all = mailbox.store.list(&scope, 10).expect("a list");
    assert_eq!(seen, all.iter().map(|row| row.id).collect::<Vec<_>>());
    assert_eq!(seen.len(), 5);
}

/// Reads the text of a message while its headers are analysed.
struct Overtaken(Arc<MailStore>);

impl Intake for Overtaken {
    fn rule_version(&self) -> u32 {
        2
    }

    fn pending(&self, message: &PendingMessage, _: Origin) -> Result<AnalysisRecord, PortError> {
        let raw = b"From: abuse@host.example\r\n\r\nWithin 24 hours.";
        let whole = MimeParser
            .parse(raw, None, ReadStage::Complete)
            .expect("a message");
        self.0
            .fill_message(message.id, &whole, ReadStage::Complete)
            .map_err(PortError::unavailable)?;
        Ok(AnalysisRecord {
            place: Place::Ordinary,
            ..AnalysisRecord::default()
        })
    }
}

#[test]
fn what_the_headers_said_never_replaces_the_text() {
    let mailbox = Mailbox::new();
    let store = &mailbox.store;
    let id = mailbox.receive(mailbox.inbox, 1, "ticket", ReadStage::Headers);

    let placed = Placer::new(store.clone(), Arc::new(Overtaken(store.clone())))
        .place(id, Origin::New)
        .expect("a place");

    assert_eq!(placed, Place::Unclear);
    assert_eq!(store.waiting(10).ok(), Some(vec![id]));
}

/// Writes for several messages at once, and the disk refuses it at the end.
#[derive(Default)]
struct FullDisk(Mutex<Vec<MessageId>>);

impl Intake for FullDisk {
    fn rule_version(&self) -> u32 {
        2
    }

    fn together(&self, analyse: &mut dyn FnMut()) -> Result<(), PortError> {
        analyse();
        Err(PortError::NotFound("room".into()))
    }

    fn pending(
        &self,
        message: &PendingMessage,
        origin: Origin,
    ) -> Result<AnalysisRecord, PortError> {
        Rules.pending(message, origin)
    }

    fn stalled(&self, id: MessageId, _: &(dyn Error + 'static)) {
        self.0.lock().expect("a list").push(id);
    }
}

#[test]
fn nothing_is_marked_when_the_writes_of_a_batch_were_refused() {
    let mailbox = Mailbox::new();
    let store = &mailbox.store;
    let ids: Vec<_> = (1..=3)
        .map(|uid| mailbox.receive(mailbox.inbox, uid, &uid.to_string(), ReadStage::Complete))
        .collect();
    let intake = Arc::new(FullDisk::default());

    Placer::new(store.clone(), intake.clone())
        .place_many(ids.clone(), |_| Ok(Origin::History))
        .expect("each of them is noted");

    assert_eq!(*intake.0.lock().expect("a list"), ids);
    assert_eq!(store.waiting(10).expect("a list").len(), 3);
    assert_eq!(mailbox.list(Place::Unclear).len(), 3);
}
