//! To whom an answer goes, and from which address.

use letter_accounts::{Account, Endpoint, OwnAddress, Security};
use letter_mail::{
    Address, AnswerTo, Draft, FolderRole, MailStore, MessageState, MimeParser, Original,
    OriginalText,
};

fn account() -> Account {
    let endpoint = || Endpoint::new("127.0.0.1", 1, Security::Plain, "me@example.com");
    let mut account =
        Account::new("Mira", "me@example.com", endpoint(), endpoint()).expect("an account");
    let mut alias = OwnAddress::new("info@firm.example").expect("an address");
    alias.name = "Firm".into();
    account.set_address(alias).expect("an own address");
    account
}

/// Begins a message about the one with these headers, as the program does it:
/// from what the store kept.
fn begin<T>(
    role: FolderRole,
    headers: &str,
    make: impl Fn(&letter_mail::Message, &letter_core::MessageContent, &Account) -> T,
) -> T {
    let raw = format!("{}\r\n\r\nText\r\n", headers.trim().replace('\n', "\r\n"));
    let store = MailStore::in_memory().expect("a store");
    let account = account();
    let folder = store
        .save_folder(&account.id, "Folder", "Folder", role)
        .expect("a folder");
    let parsed = MimeParser
        .parse(raw.as_bytes(), None, letter_mail::ReadStage::Complete)
        .expect("a message");
    let id = store
        .insert_message(&account.id, folder, &parsed, MessageState::default())
        .expect("a store")
        .expect("a new message");
    let message = store.message(id).expect("a message");
    make(&message, &store.content(id).expect("its content"), &account)
}

fn answer(role: FolderRole, headers: &str, to: AnswerTo) -> Draft {
    begin(role, headers, |message, content, account| {
        Draft::answer(message, content, account, to)
    })
}

fn emails(people: &[Address]) -> Vec<&str> {
    people.iter().map(|person| person.email.as_str()).collect()
}

const OFFER: &str = "\
Message-ID: <offer@example.net>
References: <root@example.net>
From: Ann <ann@example.net>
To: Info <INFO@firm.example>, bob@example.net
Cc: me@example.com, Carl <carl@example.net>, Bob <bob@example.net>
Subject: Offer";

#[test]
fn an_answer_goes_to_the_sender_from_the_address_that_was_written_to() {
    let draft = answer(FolderRole::Inbox, OFFER, AnswerTo::One);

    assert_eq!(emails(&draft.to), ["ann@example.net"]);
    assert!(draft.cc.is_empty());
    assert_eq!(draft.from, Some(Address::new("Firm", "info@firm.example")));
    assert_eq!(draft.subject, "Re: Offer");
    assert_eq!(draft.in_reply_to.as_deref(), Some("offer@example.net"));
    assert_eq!(draft.references, ["root@example.net", "offer@example.net"]);
}

#[test]
fn an_answer_to_all_leaves_out_every_own_address_and_names_nobody_twice() {
    let draft = answer(FolderRole::Inbox, OFFER, AnswerTo::All);

    assert_eq!(emails(&draft.to), ["ann@example.net", "bob@example.net"]);
    assert_eq!(emails(&draft.cc), ["carl@example.net"]);
}

#[test]
fn reply_to_wins_unless_it_names_the_user() {
    // A form on the website of the user.
    let form = "From: info@firm.example\nReply-To: visitor@example.net\nTo: info@firm.example";
    // A shop that puts the customer there.
    let shop = "From: shop@example.org\nReply-To: me@example.com\nTo: me@example.com";
    let note = "From: me@example.com\nTo: me@example.com";

    for (headers, expected) in [
        (form, "visitor@example.net"),
        (shop, "shop@example.org"),
        (note, "me@example.com"),
    ] {
        for to in [AnswerTo::One, AnswerTo::All] {
            let draft = answer(FolderRole::Inbox, headers, to);
            assert_eq!(emails(&draft.to), [expected]);
        }
    }
}

#[test]
fn a_blind_copy_is_answered_from_the_address_it_came_to() {
    let list = "From: ann@example.net\nTo: team@example.net\nSubject: re: Plan";

    let known = format!("Delivered-To: info@firm.example\n{list}");
    let draft = answer(FolderRole::Inbox, &known, AnswerTo::One);
    assert_eq!(draft.from, Some(Address::new("Firm", "info@firm.example")));
    assert_eq!(draft.subject, "re: Plan");

    assert_eq!(answer(FolderRole::Inbox, list, AnswerTo::One).from, None);
}

#[test]
fn answering_a_sent_mail_writes_to_its_recipients_again() {
    let sent = "From: info@firm.example\nTo: ann@example.net, bob@example.net\nSubject: Offer";

    let one = answer(FolderRole::Sent, sent, AnswerTo::One);
    let all = answer(FolderRole::Sent, sent, AnswerTo::All);

    assert_eq!(emails(&one.to), ["ann@example.net"]);
    assert_eq!(emails(&all.to), ["ann@example.net", "bob@example.net"]);
    assert_eq!(all.from, Some(Address::new("Firm", "info@firm.example")));
}

#[test]
fn a_forwarded_mail_stays_in_its_thread_but_is_no_answer() {
    let draft = begin(FolderRole::Inbox, OFFER, |message, content, account| {
        let original = Original::Forwarded(OriginalText::default());
        Draft::forward(message, content, account, original)
    });

    assert_eq!(draft.subject, "Fwd: Offer");
    assert!(draft.to.is_empty() && draft.in_reply_to.is_none());
    assert_eq!(draft.references, ["root@example.net", "offer@example.net"]);
    assert_eq!(draft.from, Some(Address::new("Firm", "info@firm.example")));
}
