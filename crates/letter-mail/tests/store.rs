//! Conversations and search, through the public store API.

use chrono::{TimeDelta, Utc};
use letter_accounts::AccountId;
use letter_core::{Alternative, AlternativeKind, Arrival, MessageContent};
use letter_mail::{
    Address, FolderRole, HtmlBody, IncomingMessage, InlineImage, MailStore, MessageState,
};

const OWNER: &str = "me@example.com";

fn message(rfc_id: &str, from: (&str, &str), to: &str, body: &str) -> IncomingMessage {
    IncomingMessage {
        rfc_id: rfc_id.into(),
        sent_at: Utc::now(),
        arrival: Arrival::default(),
        body: body.into(),
        html: None,
        content: MessageContent {
            message_id: Some(rfc_id.into()),
            from: vec![Address::new(from.0, from.1)],
            to: vec![Address::new("", to)],
            subject: "Lunch".into(),
            alternatives: vec![Alternative::whole(AlternativeKind::Plain, body)],
            ..MessageContent::default()
        },
    }
}

fn with_uid(uid: u32) -> MessageState {
    MessageState {
        uid: Some(uid),
        ..MessageState::default()
    }
}

#[test]
fn both_directions_of_a_dialogue_form_one_chat() {
    let store = MailStore::in_memory().unwrap();
    let account = AccountId::from_address(OWNER);
    let inbox = store
        .save_folder(&account, "INBOX", "Inbox", FolderRole::Inbox)
        .unwrap();
    let sent = store
        .save_folder(&account, "Sent", "Sent", FolderRole::Sent)
        .unwrap();
    let question = message("a", ("Ann", "ann@example.com"), OWNER, "Friday?");
    let mut answer = message("b", ("", OWNER), "ann@example.com", "Yes");
    answer.sent_at += TimeDelta::minutes(5);

    store
        .insert_message(&account, inbox, &question, with_uid(1))
        .unwrap();
    store
        .insert_message(&account, sent, &answer, with_uid(1))
        .unwrap();

    let chats = store.chats(None, 10).unwrap();
    assert_eq!(chats.len(), 1);
    assert_eq!(chats[0].title, "Ann");
    assert_eq!(chats[0].preview, "Yes");
    assert_eq!(chats[0].unread, 1);
    let bodies: Vec<String> = store
        .chat(&account, &chats[0].key)
        .unwrap()
        .into_iter()
        .map(|message| message.body)
        .collect();
    assert_eq!(bodies, ["Friday?", "Yes"]);
}

#[test]
fn a_sent_message_is_not_duplicated_by_the_servers_copy() {
    let store = MailStore::in_memory().unwrap();
    let account = AccountId::from_address(OWNER);
    let sent = store
        .save_folder(&account, "Sent", "Sent", FolderRole::Sent)
        .unwrap();
    let outgoing = message("a", ("", OWNER), "ann@example.com", "Hi");

    store
        .insert_message(&account, sent, &outgoing, MessageState::default())
        .unwrap();
    store
        .insert_message(&account, sent, &outgoing, with_uid(7))
        .unwrap();

    assert_eq!(store.known_uids(sent).unwrap(), [7]);
    assert_eq!(store.chats(None, 10).unwrap().len(), 1);
}

#[test]
fn search_matches_word_beginnings_and_survives_query_syntax() {
    let store = MailStore::in_memory().unwrap();
    let account = AccountId::from_address(OWNER);
    let inbox = store
        .save_folder(&account, "INBOX", "Inbox", FolderRole::Inbox)
        .unwrap();
    let invoice = message(
        "a",
        ("Ann", "ann@example.com"),
        OWNER,
        "Счёт за хостинг во вложении",
    );
    store
        .insert_message(&account, inbox, &invoice, with_uid(1))
        .unwrap();

    assert_eq!(store.search(None, "хост ann", 10).unwrap().len(), 1);
    assert!(store.search(None, "\" OR NEAR(*", 10).unwrap().is_empty());
}

#[test]
fn search_finds_a_word_however_its_accents_and_capitals_are_typed() {
    let store = MailStore::in_memory().unwrap();
    let account = AccountId::from_address(OWNER);
    let inbox = store
        .save_folder(&account, "INBOX", "Inbox", FolderRole::Inbox)
        .unwrap();
    let body = "Αθήνα, οδός Ερμού. Neue Straße. IŞIK faturası. Łódź. Ёлка";
    let mail = message("a", ("Ann", "ann@example.com"), OWNER, body);
    store
        .insert_message(&account, inbox, &mail, with_uid(1))
        .unwrap();

    for query in [
        "αθηνα",
        "ΟΔΟΣ",
        "STRASSE",
        "straße",
        "ışık",
        "isik",
        "lodz",
        "ЕЛКА",
    ] {
        let found = store.search(None, query, 10).unwrap();
        assert_eq!(found.len(), 1, "{query}");
    }
}

#[test]
fn a_designed_message_keeps_its_markup_and_pictures() {
    let store = MailStore::in_memory().unwrap();
    let account = AccountId::from_address(OWNER);
    let inbox = store
        .save_folder(&account, "INBOX", "Inbox", FolderRole::Inbox)
        .unwrap();
    let html = HtmlBody {
        markup: "<p>Привет</p>".repeat(100),
        images: vec![InlineImage {
            content_id: "logo".into(),
            data: vec![0, 159, 1],
        }],
    };
    let mut designed = message("a", ("Ann", "ann@example.com"), OWNER, "Hi");
    designed.html = Some(html.clone());

    let id = store
        .insert_message(&account, inbox, &designed, with_uid(1))
        .unwrap()
        .unwrap();

    assert!(store.message(id).unwrap().has_html);
    assert_eq!(store.html(id).unwrap(), Some(html));
}
