use std::sync::{Arc, Mutex};

use letter_accounts::AccountId;
use letter_core::{Gap, MessageContent, Place, PortError};
use letter_mail::{
    AnalysisRecord, DocumentReader, DocumentState, Documents, FolderRole, Intake, MailStore,
    MessageId, MessageState, MimeParser, Origin, PendingMessage, Placer, ReadStage,
};
use lettre::{
    Message,
    message::{Attachment, MultiPart, SinglePart, header::ContentType},
};

use super::{files::pdf, helper};

const OWNER: &str = "ops@example.com";

/// Remembers what the analysis got to see.
#[derive(Default)]
struct Judge(Mutex<Vec<MessageContent>>);

impl Judge {
    fn last(&self) -> MessageContent {
        let seen = self.0.lock().expect("the contents");
        seen.last().cloned().expect("a content")
    }
}

impl Intake for Judge {
    fn rule_version(&self) -> u32 {
        1
    }

    fn pending(&self, message: &PendingMessage, _: Origin) -> Result<AnalysisRecord, PortError> {
        let content = message.content.clone();
        self.0.lock().expect("the contents").push(content);
        Ok(AnalysisRecord {
            place: Place::Unclear,
            rule_version: 1,
            records: Vec::new(),
        })
    }
}

fn letter(file: &[u8]) -> Vec<u8> {
    let kind = ContentType::parse("application/pdf").expect("a media type");
    let parts = MultiPart::mixed()
        .singlepart(SinglePart::plain("See the letter.".to_owned()))
        .singlepart(Attachment::new("letter.pdf".to_owned()).body(file.to_vec(), kind));
    let message = Message::builder()
        .from("billing@host.example".parse().expect("an address"))
        .to(OWNER.parse().expect("an address"))
        .subject("Letter attached")
        .multipart(parts);
    message.expect("a message").formatted()
}

fn add(store: &MailStore, raw: &[u8]) -> MessageId {
    let account = AccountId::from_address(OWNER);
    let inbox = store
        .save_folder(&account, "INBOX", "Inbox", FolderRole::Inbox)
        .expect("a folder");
    let message = MimeParser
        .parse(raw, None, ReadStage::Complete)
        .expect("a message");
    let state = MessageState {
        uid: Some(1),
        stage: ReadStage::Complete,
        ..MessageState::default()
    };
    let id = store
        .insert_message(&account, inbox, &message, state)
        .expect("a store");
    id.expect("a new message")
}

struct Desk {
    store: Arc<MailStore>,
    judge: Arc<Judge>,
    documents: Documents,
}

impl Desk {
    fn new(store: MailStore, program: std::path::PathBuf) -> Self {
        let store = Arc::new(store);
        let judge = Arc::new(Judge::default());
        let placer = Placer::new(store.clone(), judge.clone());
        let reader = DocumentReader::new(program, Vec::new());
        Self {
            documents: Documents::new(store.clone(), placer, reader),
            store,
            judge,
        }
    }

    fn found(&self, word: &str) -> usize {
        let found = self.store.search(None, word, 10);
        found.expect("a search").len()
    }
}

fn in_memory() -> MailStore {
    MailStore::in_memory().expect("a store")
}

#[tokio::test]
async fn the_text_of_a_file_is_found_and_judged() {
    let desk = Desk::new(in_memory(), helper());
    let raw = letter(&pdf("Suspension of shopwindow"));
    let id = add(&desk.store, &raw);
    // Without the source there is nothing to read; it has to be brought first.
    assert!(
        desk.documents
            .read_waiting(5)
            .await
            .expect("a run")
            .is_empty()
    );
    assert_eq!(
        desk.store.documents_without_source(5).expect("a list"),
        [id]
    );
    desk.store.save_source(id, &raw).expect("a stored source");
    assert_eq!(desk.found("shopwindow"), 0);

    let placed = desk.documents.read_waiting(5).await.expect("a run");

    assert_eq!(placed, [(id, Place::Unclear)]);
    assert_eq!(desk.found("shopwindow"), 1);
    assert_eq!(desk.found("letter"), 1);
    let judged = desk.judge.last();
    assert!(
        judged.file_texts[0]
            .text
            .contains("Suspension of shopwindow")
    );
    assert_eq!(judged.file_texts[0].name, "letter.pdf");
    assert!(judged.gaps.is_empty());
    assert_eq!(
        desk.store.documents(id).expect("the documents"),
        [(0, DocumentState::Read)]
    );
    assert!(
        desk.documents
            .read_waiting(5)
            .await
            .expect("a run")
            .is_empty()
    );
}

#[tokio::test]
async fn a_broken_file_is_a_gap_and_is_not_tried_again() {
    let desk = Desk::new(in_memory(), helper());
    let raw = letter(b"%PDF-1.4 torn");
    let id = add(&desk.store, &raw);
    desk.store.save_source(id, &raw).expect("a stored source");

    desk.documents.read_waiting(5).await.expect("a run");

    assert_eq!(desk.judge.last().gaps, [Gap::File("letter.pdf".to_owned())]);
    assert!(
        desk.documents
            .read_waiting(5)
            .await
            .expect("a run")
            .is_empty()
    );
}

#[tokio::test]
async fn a_file_waits_while_the_helper_is_missing() {
    let desk = Desk::new(in_memory(), "/nowhere/reader".into());
    let raw = letter(&pdf("Text"));
    let id = add(&desk.store, &raw);
    desk.store.save_source(id, &raw).expect("a stored source");

    assert!(desk.documents.read_waiting(5).await.is_err());

    let states = desk.store.documents(id).expect("the documents");
    assert_eq!(states, [(0, DocumentState::Waiting)]);
}

#[tokio::test]
async fn a_store_of_the_version_before_keeps_its_mail_and_gets_the_texts() {
    let directory = tempfile::tempdir().expect("a directory");
    let path = directory.path().join("mail.sqlite3");
    let raw = letter(&pdf("Suspension of shopwindow"));
    let store = MailStore::open(&path).expect("a store");
    let id = add(&store, &raw);
    store.save_source(id, &raw).expect("a stored source");
    drop(store);
    rusqlite::Connection::open(&path)
        .and_then(|file| {
            file.execute_batch(
                "DROP TABLE documents; DROP TABLE meetings; DROP TABLE unlisted;
                 DROP TABLE unproven_letters;
                 PRAGMA user_version = 12;",
            )
        })
        .expect("a file of version 12");

    let desk = Desk::new(MailStore::open(&path).expect("a store"), helper());
    let placed = desk.documents.read_waiting(5).await.expect("a run");

    assert_eq!(placed.len(), 1);
    assert_eq!(placed[0].0, id);
    assert_eq!(desk.found("shopwindow"), 1);
}
