//! What the store knows for somebody who writes, and mail set aside as spam.

use crate::mailbox::{Mailbox, OWNER, mail};
use letter_core::{FactRecord, Place};
use letter_mail::{Address, AnalysisRecord, FolderRole, MailScope};

#[test]
fn people_the_user_wrote_to_come_first_with_the_address_that_was_used() {
    let mailbox = Mailbox::new();
    let (inbox, sent) = (
        mailbox.folder(FolderRole::Inbox),
        mailbox.folder(FolderRole::Sent),
    );
    let mut question = mail("question", 30, "When?");
    question.content.from = vec![Address::new("Petr N.", "petr@example.org")];
    let question = mailbox.receive(inbox, 1, &question).expect("a message");
    mailbox.receive(inbox, 2, &mail("ticket", 1, "Locked"));
    let store = &mailbox.store;
    let answered = || {
        let exchange = store.last_exchange(question).expect("dates");
        exchange.answered_at().map(|at| at.timestamp())
    };
    assert_eq!(answered(), None);

    let mut passed_on = mail("passed-on", 20, "Can you tell him?");
    passed_on.content.from = vec![Address::new("Ops", OWNER)];
    passed_on.content.to = vec![Address::new("", "eva@example.org")];
    passed_on.content.references = vec!["question@host.example".into()];
    mailbox.receive(sent, 2, &passed_on);
    assert_eq!(answered(), None);

    let mut answer = mail("answer", 10, "Tomorrow");
    answer.content.from = vec![Address::new("Ops", OWNER)];
    answer.content.to = vec![Address::new("", "petr@example.org")];
    answer.content.in_reply_to = Some("question@host.example".into());
    mailbox.receive(sent, 1, &answer);

    let people = store.correspondents(10).expect("people");
    let name = store.signature_of("host.example").expect("a name");
    assert_eq!(name.as_deref(), Some("Host Nord"));
    let first = &people[0];
    assert_eq!(
        (first.name.as_str(), first.email.as_str()),
        ("Petr N.", "petr@example.org")
    );
    let from = (mailbox.account.clone(), OWNER.to_owned());
    assert_eq!(first.written_from, Some(from));
    assert_eq!(people[2].email, "abuse@host.example");
    assert_eq!(people[2].written_from, None);
    assert_eq!(answered(), Some(answer.sent_at.timestamp()));
}

#[test]
fn spam_lists_the_folder_of_the_server_and_what_letter_set_aside() {
    let mailbox = Mailbox::new();
    let (inbox, spam) = (
        mailbox.folder(FolderRole::Inbox),
        mailbox.folder(FolderRole::Spam),
    );
    let on_server = mailbox.receive(spam, 1, &mail("prize", 3, "You won"));
    let set_aside = mailbox.receive(inbox, 1, &mail("coins", 2, "Double it"));
    let ordinary = mailbox.receive(inbox, 2, &mail("invoice", 1, "Paid"));
    mailbox.place(set_aside.expect("a message"), Place::Spam);
    mailbox.place(ordinary.expect("a message"), Place::Ordinary);

    let list = mailbox.list(MailScope::Role {
        account: None,
        role: FolderRole::Spam,
    });
    assert_eq!(
        [list.first().copied(), list.get(1).copied()],
        [set_aside, on_server]
    );
    assert_eq!(list.len(), 2);
}

/// The second judgement of most mail says the same again. For 67,000 mails that
/// was several gigabytes of writing.
#[test]
fn the_same_judgement_is_not_written_twice() {
    let mailbox = Mailbox::new();
    let inbox = mailbox.folder(FolderRole::Inbox);
    let id = mailbox.receive(inbox, 1, &mail("invoice", 1, "Paid"));
    let id = id.expect("a message");
    let mut record = AnalysisRecord {
        place: Place::Unclear,
        rule_version: 2,
        records: vec![FactRecord {
            kind: "kind".into(),
            value: "value".into(),
            source: None,
        }],
    };
    let store = &mailbox.store;
    let save = |record: &AnalysisRecord| {
        store.save_analysis(id, record).expect("saved");
        store.change_mark().expect("a mark")
    };
    let first = save(&record);
    assert_eq!(save(&record), first);

    record.records[0].value = "another".into();
    assert_ne!(save(&record), first);
    assert_eq!(store.facts(id).ok(), Some(record.records.clone()));
    let second = store.change_mark().expect("a mark");
    record.place = Place::Ordinary;
    assert_ne!(save(&record), second);
    assert_eq!(store.place_of(id).ok(), Some(Place::Ordinary));
}
