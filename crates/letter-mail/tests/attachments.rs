//! Attachments on their way out and back in.

use letter_accounts::{Account, AccountId, Endpoint, Security};
use letter_mail::{
    Address, AttachedFile, Draft, FolderRole, MailStore, MessageState, MimeComposer, MimeParser,
    ReadStage,
};

const OWNER: &str = "me@example.com";

fn draft_with(files: &[(&str, &[u8])]) -> Vec<u8> {
    let endpoint = || Endpoint::new("127.0.0.1", 1, Security::Plain, OWNER);
    let account = Account::new("Me", OWNER, endpoint(), endpoint()).expect("an account");
    let draft = Draft {
        to: Address::parse_list("ann@example.com"),
        subject: "Files".into(),
        body: "See below".into(),
        files: files
            .iter()
            .map(|(name, data)| AttachedFile {
                name: (*name).into(),
                data: data.to_vec(),
            })
            .collect(),
        ..Draft::default()
    };
    MimeComposer.compose(&account, &draft).expect("a message")
}

#[test]
fn files_arrive_with_their_names_and_exact_bytes() {
    let binary: Vec<u8> = (0..=255).cycle().take(5000).collect();
    let files: [(&str, &[u8]); 3] = [
        ("Смета на январь, версия 2.pdf", &binary),
        ("notes.txt", b"one\ntwo\r\n"),
        ("page.mht", b"MIME-Version: 1.0\n\nx"),
    ];

    let raw = draft_with(&files);

    let message = MimeParser
        .parse(&raw, None, ReadStage::Complete)
        .expect("a message");
    assert_eq!(message.body, "See below");
    assert_eq!(message.content.attachments.len(), 3);
    // Only a message that travels unpacked may call itself one.
    assert!(!String::from_utf8_lossy(&raw).contains("message/rfc822"));
    for (index, (name, data)) in files.iter().enumerate() {
        let file = MimeParser.attached_file(&raw, index).expect("a file");
        assert_eq!((file.name.as_str(), file.data.as_slice()), (*name, *data));
        assert_eq!(message.content.attachments[index].name, *name);
        assert_eq!(message.content.attachments[index].size, data.len() as u64);
    }
}

#[test]
fn names_from_senders_cannot_leave_the_folder_or_pose_as_documents() {
    let raw = "From: ann@example.com\r\nContent-Type: multipart/mixed; boundary=b\r\n\r\n\
        --b\r\nContent-Type: text/plain\r\n\r\nHi\r\n\
        --b\r\nContent-Type: text/plain; name=\"../../.bashrc\"\r\n\
        Content-Disposition: attachment\r\n\r\nx\r\n\
        --b\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment;\r\n\
        \tfilename*=utf-8''photo%E2%80%AEgpj.exe\r\n\r\nx\r\n\
        --b\r\nContent-Type: application/pdf\r\nContent-Disposition: attachment\r\n\r\nx\r\n\
        --b\r\nContent-Type: message/rfc822\r\n\r\nSubject: Inner\r\n\r\nText\r\n--b--\r\n";

    let message = MimeParser
        .parse(raw.as_bytes(), None, ReadStage::Complete)
        .expect("a message");

    let names: Vec<_> = message
        .content
        .attachments
        .iter()
        .map(|file| &file.name)
        .collect();
    assert_eq!(
        names,
        [
            ".bashrc",
            "photogpj.exe",
            "attachment-3.pdf",
            "attachment-4.eml"
        ]
    );
    let inner = MimeParser
        .attached_file(raw.as_bytes(), 3)
        .expect("the inner message");
    assert!(inner.data.starts_with(b"Subject: Inner"));
}

#[test]
fn completing_a_large_message_replaces_its_cut_off_part() {
    let store = MailStore::in_memory().expect("a store");
    let account = AccountId::from_address(OWNER);
    let inbox = store
        .save_folder(&account, "INBOX", "Inbox", FolderRole::Inbox)
        .expect("a folder");
    let raw = draft_with(&[("a.bin", &[7; 3000]), ("b.bin", &[8; 3000])]);
    let state = MessageState {
        uid: Some(1),
        stage: ReadStage::Cut,
        ..MessageState::default()
    };
    let beginning = MimeParser
        .parse(&raw[..raw.len() / 2], None, ReadStage::Cut)
        .expect("its beginning");
    let id = store
        .insert_message(&account, inbox, &beginning, state)
        .expect("a store")
        .expect("a new message");
    assert!(store.message(id).expect("a message").state.is_partial());

    let mut complete = MimeParser
        .parse(&raw, None, ReadStage::Complete)
        .expect("a message");
    complete.body = "Lighthouse".into();
    store
        .complete_message(id, complete.clone(), &raw)
        .expect("a change");

    let message = store.message(id).expect("a message");
    assert!(!message.state.is_partial());
    assert_eq!(message.attachments, complete.content.attachments);
    assert_eq!(store.source(id).expect("a source"), Some(raw));
    let found = |query| {
        store
            .search(None, query, 10)
            .map(|found| found.len())
            .expect("a search")
    };
    assert_eq!((found("lighthouse"), found("below")), (1, 0));
}
