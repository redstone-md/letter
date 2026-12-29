//! Changes, drafts and letters without a server. All mail is invented.

use chrono::Utc;
use letter_core::Address;
use letter_mail::{
    Draft, DraftId, DraftStore, FolderRole, MailChange, MailScope, MessageId, MessageState,
    MimeParser, OutgoingId, Posting, ReadStage,
};

use super::{
    post_box::{LocalPost, PostBox},
    *,
};

mod ends;

const ME: &str = "ops@me.example";

struct Bench {
    store: Arc<MailStore>,
    work: Arc<WorkStore>,
    dispatch: Dispatch,
}

impl Bench {
    fn new() -> Self {
        let store = Arc::new(MailStore::in_memory().expect("a mail store"));
        let work = Arc::new(WorkStore::in_memory().expect("a work store"));
        for role in FolderRole::STANDARD {
            let name = role.as_str();
            store
                .save_folder(&account().id, name, name, role)
                .expect("a folder");
        }
        let dispatch = Dispatch::new(store.clone(), work.clone()).expect("a dispatch");
        Self {
            store,
            work,
            dispatch,
        }
    }

    fn receive(&self) -> MessageId {
        self.receive_as("1@host-nord.example")
    }

    fn receive_as(&self, rfc_id: &str) -> MessageId {
        let raw = format!(
            "From: Host <support@host-nord.example>\r\nTo: ops@me.example\r\n\
             Message-ID: <{rfc_id}>\r\nSubject: Maintenance\r\n\r\nTonight.\r\n"
        );
        let inbox = self
            .store
            .folder_with_role(&account().id, FolderRole::Inbox)
            .expect("the inbox");
        let message = MimeParser
            .parse(raw.as_bytes(), None, ReadStage::Complete)
            .expect("a message");
        self.store
            .insert_message(&account().id, inbox.id, &message, MessageState::default())
            .expect("inserted")
            .expect("a new message")
    }

    fn count(&self, role: FolderRole) -> usize {
        let account = None;
        let scope = MailScope::Role { account, role };
        self.store.list(&scope, 10).expect("a list").len()
    }

    /// Writes a letter and hands it to the outbox at once.
    fn send(&self) -> (DraftId, OutgoingId) {
        let (me, now) = (account(), Utc::now());
        let draft = Draft {
            to: vec![Address::new("", "support@host-nord.example")],
            subject: "Port 25".into(),
            body: "Please open it for 192.0.2.7.".into(),
            ..Draft::default()
        };
        let drafts = &self.dispatch.drafts;
        let id = drafts.create(now, &me.id, None, &draft).expect("a draft");
        drafts.close(id);
        let posting = Posting {
            draft: Some(id),
            send_after: now,
            follow_up: Some("close:7".into()),
            answers_case: None,
            replaces_unclear: false,
        };
        let letter = self.dispatch.post.post(&me, &draft, posting);
        (id, letter.expect("written down"))
    }
}

fn account() -> letter_accounts::Account {
    letter_accounts::Account::from_address("Ops", ME).expect("an account")
}

#[test]
fn an_archived_mail_comes_back() {
    let bench = Bench::new();
    let id = bench.receive();
    let archive = MailChange::Move(FolderRole::Archive);
    let written = bench.dispatch.change(archive, &[id], "").expect("archived");
    assert!(written.accounts.contains(&account().id));
    assert_eq!(bench.count(FolderRole::Inbox), 0);
    assert_eq!(bench.count(FolderRole::Archive), 1);
    bench.dispatch.undo(&written.jobs).expect("undone");
    assert_eq!(bench.count(FolderRole::Inbox), 1);
    assert_eq!(bench.count(FolderRole::Archive), 0);
}

#[tokio::test]
async fn a_draft_lives_until_its_letter_is_out() {
    let bench = Bench::new();
    let (draft, letter) = bench.send();
    assert!(bench.dispatch.settle_sent().expect("nothing").is_empty());
    let waiting = bench.dispatch.letter_of(draft).expect("the outbox");
    assert_eq!(waiting.map(|waiting| waiting.id), Some(letter));
    let text = bench.dispatch.text_of(letter).expect("its text");
    assert!(text.is_some_and(|text| text.contains("192.0.2.7")));

    let post = LocalPost {
        store: bench.store.clone(),
        work: bench.work.clone(),
    };
    post.empty().await.expect("sent");
    assert_eq!(bench.count(FolderRole::Sent), 1);
    let settled = bench.dispatch.settle_sent().expect("settled");
    let key = settled.first().and_then(|sent| sent.key.clone());
    let copy = bench.store.ids_of(key.as_ref().expect("its copy"));
    assert_eq!(copy.expect("a look").len(), 1);
    let sent = SentLetter {
        id: letter,
        subject: "Port 25".into(),
        is_copy_due: true,
        is_new: true,
        is_open: false,
        key,
        account: account().id,
        follow_up: Some("close:7".into()),
    };
    assert_eq!(settled, [sent]);
    assert!(bench.work.drafts().expect("the drafts").is_empty());
    assert!(bench.dispatch.unsent().expect("the outbox").is_empty());
}
