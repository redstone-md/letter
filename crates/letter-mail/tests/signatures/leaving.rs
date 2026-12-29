//! Leaving a newsletter, from the click to what became of it.

use std::sync::{Arc, Mutex};

use chrono::{DateTime, TimeDelta, Utc};
use futures::{FutureExt, future::BoxFuture};
use letter_accounts::{Account, Credentials, Endpoint, MemorySecretStore, Security};
use letter_mail::{
    FolderRole, MailStore, MessageId, MessageState, MimeParser, OneClick, OutboxLog, OutgoingMail,
    ReadStage, SignatureVerifier, Unsubscribe, UnsubscribeError, UnsubscribeLog, UnsubscribeResult,
    UnsubscribeState, Unsubscriber,
};
use letter_work::WorkStore;
use reqwest::Url;

use super::{
    KEY_NAME, PUBLIC,
    dns::Dns,
    record,
    vouching::{BOTH, newsletter, signed},
};

/// Gives the answers in turn and keeps the addresses.
#[derive(Default)]
struct Sender {
    asked: Mutex<Vec<String>>,
    answers: Mutex<Vec<UnsubscribeResult>>,
}

impl OneClick for Sender {
    fn request(&self, url: Url) -> BoxFuture<'_, UnsubscribeResult> {
        self.asked.lock().expect("a list").push(url.into());
        let answer = self.answers.lock().expect("a list").pop();
        async move { answer.unwrap_or(UnsubscribeResult::Requested) }.boxed()
    }
}

struct Desk {
    dns: Dns,
    account: Account,
    store: Arc<MailStore>,
    work: Arc<WorkStore>,
    sender: Arc<Sender>,
    credentials: Arc<Credentials>,
}

impl Desk {
    async fn new() -> Self {
        let dns = Dns::start().await;
        dns.publish(KEY_NAME, &record(PUBLIC));
        let endpoint = Endpoint::new("127.0.0.1", 1, Security::Plain, "ops@example.com");
        let account = Account::new("Ops", "ops@example.com", endpoint.clone(), endpoint);
        let secrets = Arc::new(MemorySecretStore::default());
        Self {
            dns,
            account: account.expect("an account"),
            store: Arc::new(MailStore::in_memory().expect("a store")),
            work: Arc::new(WorkStore::in_memory().expect("a store")),
            sender: Arc::default(),
            credentials: Arc::new(Credentials::new(secrets, Vec::new())),
        }
    }

    fn receive(&self, raw: &str, at: DateTime<Utc>) -> MessageId {
        let account = &self.account.id;
        let inbox = self
            .store
            .save_folder(account, "INBOX", "Inbox", FolderRole::Inbox);
        let mail = MimeParser.parse(raw.as_bytes(), Some(at), ReadStage::Complete);
        let id = self
            .store
            .insert_message(
                account,
                inbox.expect("a folder"),
                &mail.expect("a message"),
                MessageState::default(),
            )
            .expect("a stored message")
            .expect("a new message");
        self.store
            .save_source(id, raw.as_bytes())
            .expect("a source");
        id
    }

    /// As after a start of the program.
    fn unsubscriber(&self) -> Unsubscriber {
        Unsubscriber::new(
            self.store.clone(),
            self.work.clone(),
            self.work.clone(),
            SignatureVerifier::new(self.dns.servers()),
            self.sender.clone(),
        )
    }

    async fn run(&self, unsubscriber: &Unsubscriber) -> Option<DateTime<Utc>> {
        let accounts = std::slice::from_ref(&self.account);
        let next = unsubscriber.run(accounts, &self.credentials).await;
        next.expect("a round")
    }

    /// The newest wish after a click on this mail and a round.
    async fn leave(&self, raw: &str) -> Unsubscribe {
        let mail = self.receive(raw, Utc::now());
        let unsubscriber = self.unsubscriber();
        unsubscriber.ask(mail, true, Utc::now()).expect("a wish");
        self.run(&unsubscriber).await;
        unsubscriber.wishes().expect("the wishes").remove(0)
    }

    fn letter(&self, wish: &Unsubscribe) -> OutgoingMail {
        let id = wish.result.as_ref().and_then(|result| result.letter());
        let entry = self.work.outgoing(id.expect("a letter"));
        let entry = entry.expect("the outbox").expect("an entry");
        entry.content.mail
    }

    fn asked(&self) -> Vec<String> {
        self.sender.asked.lock().expect("a list").clone()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_signed_newsletter_gets_one_request_after_the_undo_time() {
    let desk = Desk::new().await;
    let raw = signed(&newsletter("news@host.example"), &BOTH);
    let mail = desk.receive(&raw, Utc::now());
    let unsubscriber = desk.unsubscriber();

    let unproven = unsubscriber.ask(mail, false, Utc::now());
    assert!(matches!(unproven, Err(UnsubscribeError::Unproven)));
    let later = Utc::now() + TimeDelta::seconds(10);
    let wish = unsubscriber.ask(mail, true, later).expect("a wish");
    let next = desk.run(&unsubscriber).await.expect("the end of undo");
    assert_eq!(next.timestamp_millis(), later.timestamp_millis());
    assert!(unsubscriber.take_back(wish.id).expect("undo"));
    assert!(unsubscriber.wishes().expect("the wishes").is_empty());

    unsubscriber.ask(mail, true, Utc::now()).expect("a wish");
    assert!(desk.asked().is_empty());
    desk.run(&unsubscriber).await;
    // A second click, a second round and a restart change nothing.
    let again = unsubscriber.ask(mail, true, Utc::now()).expect("a wish");
    assert_eq!(again.state, UnsubscribeState::Ended);
    assert_eq!(again.result, Some(UnsubscribeResult::Requested));
    let after = desk.unsubscriber();
    assert!(after.after_restart().expect("a start").is_empty());
    desk.run(&after).await;
    assert_eq!(desk.asked(), ["https://host.example/u/1"]);
    assert!(!after.take_back(again.id).expect("too late"));
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_signature_a_letter_goes_out_or_the_page_is_named() {
    let desk = Desk::new().await;
    let page = newsletter("news@host.example");
    let named = desk.leave(&page).await;
    let url = Url::parse("https://host.example/u/1").expect("an address");
    assert_eq!(named.result, Some(UnsubscribeResult::Page(url)));

    let letter = newsletter("offers@host.example").replace(
        "<https://host.example/u/1>",
        "<https://host.example/u/1>, <mailto:Leave-7@host.example?subject=stop>",
    );
    let written = desk.leave(&letter).await;
    let mail = desk.letter(&written);
    assert_eq!(mail.recipients, ["Leave-7@host.example"]);
    assert_eq!(
        (mail.subject.as_str(), mail.sender.as_str()),
        ("stop", "ops@example.com")
    );
    assert!(desk.asked().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_letter_to_somebody_else_needs_the_signature_of_the_sender() {
    let desk = Desk::new().await;
    let asks = |from: &str| {
        newsletter(from).replace(
            "<https://host.example/u/1>",
            "<mailto:approvals@example.com?subject=APPROVE%20payment&body=I%20approve>",
        )
    };
    // Signed, but not the header that somebody added on the way.
    let forged = signed(&asks("news@host.example"), &["From", "Subject"]);
    let refused = desk.leave(&forged).await;
    let shown = refused.possible_letter().expect("a letter to be shown");
    assert_eq!(shown.to.email, "approvals@example.com");
    assert_eq!(refused.result, Some(UnsubscribeResult::NoWay));

    let genuine = signed(&asks("offers@host.example"), &BOTH[..3]);
    let mail = desk.letter(&desk.leave(&genuine).await);
    assert_eq!(mail.recipients, ["approvals@example.com"]);
    assert_eq!(mail.subject, "unsubscribe");
    let raw = String::from_utf8(mail.raw).expect("a text");
    let (_, text) = raw.split_once("\r\n\r\n").expect("a text");
    assert_eq!(text.trim(), "unsubscribe");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stranger_cannot_take_the_name_of_a_list() {
    let desk = Desk::new().await;
    let on_list = |from: &str| {
        let head = "Subject: Sale\r\nList-Id: <news.host.example>\r\n";
        newsletter(from).replace("Subject: Sale\r\n", head)
    };
    desk.leave(&on_list("s@stranger.example")).await;

    let genuine = signed(&on_list("news@mail.host.example"), &BOTH);
    let left = desk.leave(&genuine).await;
    assert_eq!(left.result, Some(UnsubscribeResult::Requested));
    assert_eq!(
        left.content.newsletter.name,
        "list:<news.host.example>@host.example"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_without_a_network_waits_and_a_refused_one_ends() {
    let desk = Desk::new().await;
    let reason = || "a reason".to_owned();
    *desk.sender.answers.lock().expect("a list") = vec![
        UnsubscribeResult::Refused { reason: reason() },
        UnsubscribeResult::NotNow { reason: reason() },
    ];
    let raw = signed(&newsletter("news@host.example"), &BOTH);
    let waiting = desk.leave(&raw).await;
    assert_eq!(
        (waiting.state, waiting.attempts),
        (UnsubscribeState::Held, 1)
    );
    assert!(waiting.content.send_after > Utc::now());
    assert!(!waiting.still_writes());

    let now = Utc::now();
    let not_now = UnsubscribeResult::NotNow { reason: reason() };
    desk.work.put_off(waiting.id, now, &not_now).expect("now");
    let unsubscriber = desk.unsubscriber();
    desk.run(&unsubscriber).await;
    let refused = unsubscriber.wishes().expect("the wishes").remove(0);
    assert_eq!(refused.state, UnsubscribeState::Ended);
    assert!(refused.still_writes());
    assert_eq!(desk.asked().len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_newsletter_that_still_comes_after_ten_days_is_noted() {
    let desk = Desk::new().await;
    let raw =
        |id: &str, from: &str| format!("Message-ID: <{id}@host.example>\r\n{}", newsletter(from));
    let now = Utc::now();
    let mut wishes = Vec::new();
    for from in ["news@host.example", "offers@host.example"] {
        let mail = desk.receive(&raw(from, from), now - TimeDelta::days(20));
        let unsubscriber = desk.unsubscriber();
        wishes.push(unsubscriber.ask(mail, true, now).expect("a wish").id);
    }
    for id in &wishes {
        let left = now - TimeDelta::days(15);
        desk.work
            .end(*id, left, &UnsubscribeResult::Requested)
            .expect("an end");
    }
    // One wrote within the ten days only, the other one after them as well.
    desk.receive(&raw("a", "news@host.example"), now - TimeDelta::days(8));
    desk.receive(&raw("b", "offers@host.example"), now - TimeDelta::days(4));
    desk.receive(&raw("c", "news@host.example"), now - TimeDelta::days(6));

    let unsubscriber = desk.unsubscriber();
    let next = desk.run(&unsubscriber).await.expect("another look");
    assert!(next > now + TimeDelta::hours(1));
    let still = |id| {
        let all = unsubscriber.wishes().expect("the wishes");
        all.iter().any(|wish| wish.id == id && wish.still_writes())
    };
    assert_eq!(
        wishes.into_iter().map(still).collect::<Vec<_>>(),
        [false, true]
    );
}
