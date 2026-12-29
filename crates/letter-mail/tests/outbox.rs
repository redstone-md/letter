//! Every way in which the handing over of a message can end.

#[path = "support/post.rs"]
mod post;
#[path = "support/sink.rs"]
mod sink;

use std::{sync::Arc, time::Duration};

use chrono::{TimeDelta, Utc};
use letter_accounts::{
    Account, Credential, Credentials, Endpoint, OwnAddress, SecretError, SecretKey, SecretStore,
    Security,
};
use letter_mail::{
    Address, Draft, DraftStore, MailError, MailStore, MimeComposer, OutgoingId, OutgoingState,
    PostRoom, Posting, Refused, SendResult, SmtpPatience, SmtpSender,
};

use letter_work::WorkStore;
use post::{at_once, credentials, draft, entry};
use secrecy::SecretString;
use sink::{CUT, END, SILENCE, SmtpSink, TEXT};

struct Office {
    account: Account,
    log: Arc<WorkStore>,
    room: PostRoom,
}

impl Office {
    /// Its IMAP server cannot be reached, so copies wait.
    fn new(smtp_port: u16) -> Self {
        let endpoint = |port| Endpoint::new("127.0.0.1", port, Security::Plain, "me@example.com");
        let mut account = Account::new("Me", "me@example.com", endpoint(1), endpoint(smtp_port))
            .expect("an account");
        let alias = OwnAddress::new("info@firm.example").expect("an address");
        account.set_address(alias).expect("an own address");
        let log = Arc::new(WorkStore::in_memory().expect("a store"));
        let store = Arc::new(MailStore::in_memory().expect("a store"));
        Self {
            account,
            room: PostRoom::new(store, log.clone()),
            log,
        }
    }

    fn post(&self, draft: &Draft) -> OutgoingId {
        let posted = self.room.post(&self.account, draft, at_once());
        posted.expect("an entry")
    }

    async fn run(&self) {
        let credentials = credentials(&self.account, "secret");
        let accounts = std::slice::from_ref(&self.account);
        self.room.run(accounts, &credentials).await.expect("a run");
    }

    fn state(&self, id: OutgoingId) -> OutgoingState {
        entry(&self.log, id).state
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_line_cut_after_the_text_is_unclear_and_never_repeated_by_itself() {
    let server = SmtpSink::start().await;
    server.answer(END, CUT);
    let office = Office::new(server.port);
    let id = office.post(&draft());

    for _ in 0..3 {
        office.run().await;
    }

    assert_eq!(office.state(id), OutgoingState::Unclear);
    assert_eq!(server.taken().len(), 1);

    // The user decides: again, under the same Message-ID.
    server.answer(END, "250 taken");
    office.room.release(id, Utc::now()).expect("a release");
    office.run().await;

    assert_eq!(office.state(id), OutgoingState::Sent);
    let taken = server.taken();
    assert_eq!(taken.len(), 2);
    assert_eq!(taken[0].text, taken[1].text);
}

/// As on a computer whose user has not unlocked the keyring yet.
struct LockedStore;

impl SecretStore for LockedStore {
    fn get(&self, _: &SecretKey) -> Result<SecretString, SecretError> {
        Err(SecretError::Locked)
    }

    fn set(&self, _: &SecretKey, _: SecretString) -> Result<(), SecretError> {
        Err(SecretError::Locked)
    }

    fn remove(&self, _: &SecretKey) -> Result<(), SecretError> {
        Err(SecretError::Locked)
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_locked_key_store_refuses_no_letter() {
    let server = SmtpSink::start().await;
    let office = Office::new(server.port);
    let id = office.post(&draft());
    let locked = Arc::new(Credentials::new(Arc::new(LockedStore), Vec::new()));
    let accounts = std::slice::from_ref(&office.account);
    office.room.run(accounts, &locked).await.expect("a run");
    let waiting = entry(&office.log, id);
    assert_eq!(waiting.state, OutgoingState::Held);
    assert_eq!(waiting.result, Some(SendResult::KeysLocked));

    office.room.release(id, Utc::now()).expect("a release");
    office.run().await;
    assert_eq!(office.state(id), OutgoingState::Sent);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_text_for_an_unclear_message_is_not_dropped_quietly() {
    let server = SmtpSink::start().await;
    server.answer(END, CUT);
    let office = Office::new(server.port);
    let account = &office.account.id;
    let saved = office.log.create(Utc::now(), account, None, &draft());
    let saved = saved.expect("a draft");
    let post = |body: &str| {
        let posting = Posting {
            draft: Some(saved),
            ..at_once()
        };
        let draft = Draft {
            body: body.into(),
            ..draft()
        };
        office.room.post(&office.account, &draft, posting)
    };
    let id = post("Hello").expect("an entry");
    office.run().await;

    let refused = post("Hello again");
    assert!(matches!(refused, Err(MailError::AlreadyPosted(known)) if known == id));

    office.room.recall(id).expect("a recall");
    server.answer(END, "250 taken");
    post("Hello again").expect("an entry");
    office.run().await;
    assert!(server.taken()[1].text.contains("Hello again"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_line_cut_within_the_text_leaves_no_doubt() {
    let server = SmtpSink::start().await;
    server.answer(TEXT, "421 going down");
    let office = Office::new(server.port);
    let id = office.post(&Draft {
        body: "A long letter. ".repeat(400_000),
        ..draft()
    });

    office.run().await;

    let entry = entry(&office.log, id);
    assert_eq!(entry.state, OutgoingState::Held);
    assert!(matches!(entry.result, Some(SendResult::NotNow { .. })));
    assert!(entry.content.send_after > Utc::now());
}

#[tokio::test(flavor = "multi_thread")]
async fn mail_written_offline_goes_out_once_the_server_is_there() {
    // Nobody listens on this port yet.
    let mut office = Office::new(1);
    let id = office.post(&draft());
    office.run().await;
    assert_eq!(office.state(id), OutgoingState::Held);

    let server = SmtpSink::start().await;
    office.account.smtp.port = server.port;
    office.run().await;
    assert!(server.taken().is_empty(), "it waits before it tries again");
    office.room.release(id, Utc::now()).expect("a release");
    office.run().await;

    let taken = server.taken();
    assert_eq!(taken.len(), 1);
    assert_eq!(
        taken[0].recipients,
        ["ann@example.net", "hidden@example.net"]
    );
    assert!(!taken[0].text.contains("hidden@example.net"));
    // The server writes it into the headers; the name of this computer is
    // nobody's business.
    assert_eq!(taken[0].greeting, "EHLO [127.0.0.1]");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_recalled_message_never_leaves() {
    let server = SmtpSink::start().await;
    let office = Office::new(server.port);
    let posting = Posting {
        send_after: Utc::now() + TimeDelta::milliseconds(300),
        ..at_once()
    };
    let posted = office.room.post(&office.account, &draft(), posting);
    let id = posted.expect("an entry");
    office.run().await;

    let back = office.room.recall(id).expect("a recall");
    tokio::time::sleep(Duration::from_millis(400)).await;
    office.run().await;

    assert_eq!(back.expect("the message").content.mail.subject, "Offer");
    assert!(server.taken().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn two_runs_at_once_send_every_message_once() {
    let server = SmtpSink::start().await;
    let office = Office::new(server.port);
    for _ in 0..10 {
        office.post(&draft());
    }

    tokio::join!(office.run(), office.run());

    assert_eq!(server.taken().len(), 10);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refusal_names_what_was_refused() {
    let alias = "info@firm.example".to_owned();
    let not_mine = "553 5.7.1 <info@firm.example>: Sender address rejected: not owned by me";
    let cases = [
        ("AUTH", "535 5.7.8 wrong", Refused::Password),
        ("MAIL", "550 not yours", Refused::Sender(alias.clone())),
        ("RCPT", not_mine, Refused::Sender(alias.clone())),
        (
            "RCPT",
            "550 5.1.1 no such user",
            Refused::Recipient("ann@example.net".into()),
        ),
        (END, "554 5.2.252 SendAsDenied", Refused::Sender(alias)),
        (END, "552 5.3.4 too big", Refused::TooLarge),
        (END, "554 5.7.1 looks like spam", Refused::Message),
    ];
    for (step, answer, expected) in cases {
        let server = SmtpSink::start().await;
        server.answer(step, answer);
        let office = Office::new(server.port);
        let id = office.post(&Draft {
            from: Some(Address::new("Firm", "info@firm.example")),
            ..draft()
        });

        office.run().await;

        let entry = entry(&office.log, id);
        assert_eq!(entry.state, OutgoingState::Failed, "{answer}");
        let Some(SendResult::Refused { what, reason }) = entry.result else {
            panic!("{answer} is no refusal");
        };
        assert_eq!(what, expected);
        assert!(reason.contains(answer.rsplit(' ').next().expect("a word")));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_falls_silent_is_given_up_with_the_right_result() {
    let short = Duration::from_millis(200);
    let sender = SmtpSender {
        patience: SmtpPatience {
            connect: short,
            command: short,
            text: short,
            answer: short,
        },
    };
    let credential = Credential::Password("secret".into());
    for (step, is_unclear) in [
        ("EHLO", false),
        ("RCPT", false),
        ("DATA", false),
        (END, true),
    ] {
        let server = SmtpSink::start().await;
        server.answer(step, SILENCE);
        let account = Office::new(server.port).account;
        let mail = MimeComposer.prepare(&account, &draft()).expect("a mail");

        let result = sender.transmit(&account, &credential, &mail).await;

        match result {
            SendResult::Unclear { .. } => assert!(is_unclear, "{step}"),
            SendResult::NotNow { .. } => assert!(!is_unclear, "{step}"),
            other => panic!("{step}: {other:?}"),
        }
    }
}
