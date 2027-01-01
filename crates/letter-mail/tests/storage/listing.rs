//! Whole lists by their ids, and what chips leave of them.

use letter_core::{FactRecord, MailKind, Place};
use letter_mail::{Address, AnalysisRecord, FolderRole, ListFilter, MailScope, MailStore};
use rusqlite::Connection;

use crate::mailbox::{Mailbox, OWNER, mail, minutes_ago};

#[test]
fn a_whole_list_has_the_order_and_the_rows_of_its_pages() {
    let mailbox = Mailbox::new();
    let (inbox, archive) = (
        mailbox.folder(FolderRole::Inbox),
        mailbox.folder(FolderRole::Archive),
    );
    for (uid, minutes) in [(1, 30), (2, 10), (3, 20)] {
        mailbox.receive(inbox, uid, &mail(&format!("m{uid}"), minutes, "text"));
    }
    let kept = mailbox.receive(archive, 1, &mail("kept", 5, "text"));
    let everything = ListFilter::default();
    let scopes = [
        MailScope::Folder(inbox),
        MailScope::Role {
            account: Some(mailbox.account.clone()),
            role: FolderRole::Inbox,
        },
        MailScope::Place {
            account: None,
            place: Place::Unclear,
        },
        MailScope::Unread {
            account: None,
            before: minutes_ago(15),
        },
        MailScope::Spam { account: None },
    ];
    for scope in scopes {
        let ids = mailbox.store.list_ids(&scope, &everything, None);
        let ids = ids.expect("a list");
        assert_eq!(ids, mailbox.list(scope.clone()), "{scope:?}");
        let rows = mailbox.store.rows_of(&ids).expect("rows");
        assert!(rows.iter().map(|row| row.id).eq(ids.iter().copied()));
        let page = mailbox.store.list_ids(&scope, &everything, Some(2));
        assert_eq!(page.expect("a page"), ids[..ids.len().min(2)]);
    }
    let kept = kept.expect("a new message");
    let since = minutes_ago(6);
    assert!(kept.listed_at().is_some_and(|date| date > since));
}

#[test]
fn conditions_hold_together_and_a_sender_is_found_in_any_case() {
    let mailbox = Mailbox::new();
    let inbox = mailbox.folder(FolderRole::Inbox);
    let mut ids = Vec::new();
    for (uid, kind) in [
        (1, MailKind::Money),
        (2, MailKind::Person),
        (3, MailKind::Advert),
    ] {
        let mut letter = mail(&format!("m{uid}"), i64::from(uid) * 10, "text");
        if uid == 3 {
            letter.content.from = vec![Address::new("Shop", "news@shop.example")];
        }
        let id = mailbox.receive(inbox, uid, &letter).expect("new");
        let record = AnalysisRecord {
            place: Place::Quiet,
            rule_version: 1,
            records: vec![FactRecord {
                kind: FactRecord::TYPE.into(),
                value: kind.word().into(),
                source: None,
            }],
        };
        mailbox.store.save_analysis(id, &record).expect("stored");
        ids.push(id);
    }
    let scope = MailScope::Folder(inbox);
    let of = |filter: ListFilter| mailbox.store.list_ids(&scope, &filter, None).expect("ids");
    assert_eq!(
        of(ListFilter {
            kinds: vec![MailKind::Money, MailKind::Advert],
            ..ListFilter::default()
        }),
        [ids[0], ids[2]]
    );
    assert_eq!(
        of(ListFilter {
            kinds: vec![MailKind::Money, MailKind::Advert],
            sender: Some("News@Shop.example".into()),
            ..ListFilter::default()
        }),
        [ids[2]]
    );
    assert_eq!(
        of(ListFilter {
            unread_since: Some(minutes_ago(25)),
            place: Some(Place::Quiet),
            ..ListFilter::default()
        }),
        [ids[0], ids[1]]
    );
    let with_files = ListFilter {
        with_files: true,
        ..ListFilter::default()
    };
    assert!(of(with_files).is_empty());
}

/// The provider's folder and the place of this program are one list, and a
/// message that is in both is one row.
#[test]
fn spam_is_what_either_side_took_for_it() {
    let mailbox = Mailbox::new();
    let (inbox, spam) = (
        mailbox.folder(FolderRole::Inbox),
        mailbox.folder(FolderRole::Spam),
    );
    let set_aside = mailbox.receive(inbox, 1, &mail("aside", 30, "text"));
    let by_server = mailbox.receive(spam, 1, &mail("server", 20, "text"));
    let inboxes = mailbox.receive(inbox, 2, &mail("both", 10, "text"));
    let copy = mailbox.receive(spam, 2, &mail("both", 10, "text"));
    mailbox.receive(inbox, 3, &mail("good", 5, "text"));
    for id in [set_aside, inboxes] {
        mailbox.place(id.expect("new"), Place::Spam);
    }
    let found = mailbox.list(MailScope::Spam {
        account: Some(mailbox.account.clone()),
    });
    let expected = [copy, by_server, set_aside].map(|id| id.expect("new"));
    assert_eq!(found, expected);
}

/// The query names its index, and fails where an older file lacks it.
#[test]
fn a_thread_is_read_from_a_file_of_every_layout_that_is_kept() {
    for (version, lacking) in [
        (12, "documents meetings unlisted unproven_letters"),
        (13, "unproven_letters"),
        (14, ""),
    ] {
        let directory = tempfile::tempdir().expect("a directory");
        let path = directory.path().join("mail.sqlite3");
        let mailbox = Mailbox::with(MailStore::open(&path).expect("a store"), OWNER);
        let inbox = mailbox.folder(FolderRole::Inbox);
        let id = mailbox.receive(inbox, 1, &mail("m1", 5, "text"));
        let account = mailbox.account.clone();
        drop(mailbox);
        let file = Connection::open(&path).expect("the file");
        for table in lacking.split_whitespace() {
            file.execute_batch(&format!("DROP TABLE {table}"))
                .expect("dropped");
        }
        file.pragma_update(None, "user_version", version)
            .expect("set");
        drop(file);

        let store = MailStore::open(&path).expect("a store");
        let message = store.message(id.expect("new")).expect("a message");
        let thread = store.thread(&account, &message.thread_key);
        assert_eq!(thread.expect("a thread"), [message], "layout {version}");
    }
}
