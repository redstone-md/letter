//! A file that broke, and work that was interrupted.

use letter_mail::{FolderRole, MailError, MailScope, MailStore};

use crate::mailbox::{Mailbox, OWNER, mail};

#[test]
fn a_damaged_file_gives_way_to_an_empty_one() {
    let directory = tempfile::tempdir().expect("a directory");
    let path = directory.path().join("mail.sqlite3");
    std::fs::write(&path, "This was a database once. ".repeat(500)).expect("a broken file");

    let store = MailStore::open(&path).expect("a new store");
    assert!(store.was_rebuilt());
    let mailbox = Mailbox::with(store, OWNER);
    let inbox = mailbox.folder(FolderRole::Inbox);
    assert!(mailbox.receive(inbox, 1, &mail("a", 5, "Text")).is_some());
    assert!(directory.path().join("mail.sqlite3.damaged").exists());
    drop(mailbox);

    assert!(
        !MailStore::open(&path)
            .expect("the same store")
            .was_rebuilt()
    );
}

#[test]
fn damage_that_shows_later_is_repaired_at_the_next_start() {
    let directory = tempfile::tempdir().expect("a directory");
    let path = directory.path().join("mail.sqlite3");
    let mailbox = Mailbox::with(MailStore::open(&path).expect("a store"), OWNER);
    let inbox = mailbox.folder(FolderRole::Inbox);
    for uid in 1..=600 {
        mailbox.receive(inbox, uid, &mail(&uid.to_string(), 5, &"Text ".repeat(200)));
    }
    drop(mailbox);
    // The first pages still say what the file is.
    let mut bytes = std::fs::read(&path).expect("the file");
    let sound = bytes.len() * 3 / 4;
    bytes[sound..].fill(0x5a);
    std::fs::write(&path, bytes).expect("a broken file");

    let store = MailStore::open(&path).expect("a store that looks sound");
    assert!(!store.was_rebuilt());
    let read_all = || {
        let rows = store.list(&MailScope::Folder(inbox), 600)?;
        rows.iter()
            .try_for_each(|row| store.content(row.id).map(drop))
    };
    let error = read_all().expect_err("a broken page");
    store.heed(&MailError::Interrupted);
    drop(store);
    let store = MailStore::open(&path).expect("nothing was noted");
    assert!(!store.was_rebuilt());
    store.heed(&error);
    drop(store);

    assert!(MailStore::open(&path).expect("a new store").was_rebuilt());
}

#[test]
fn a_file_that_breaks_while_it_is_open_gives_way_to_an_empty_one() {
    let directory = tempfile::tempdir().expect("a directory");
    let path = directory.path().join("mail.sqlite3");
    let mailbox = Mailbox::with(MailStore::open(&path).expect("a store"), OWNER);
    let inbox = mailbox.folder(FolderRole::Inbox);
    mailbox.receive(inbox, 1, &mail("a", 5, "Text"));
    assert!(!mailbox.store.mend().expect("nothing to do"));

    let broken = rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CORRUPT);
    let error = MailError::Storage(rusqlite::Error::SqliteFailure(broken, None));
    mailbox.store.heed(&error);
    assert!(mailbox.store.mend().expect("mended"));

    assert_eq!(mailbox.store.folders(None).expect("read"), []);
    let inbox = mailbox.folder(FolderRole::Inbox);
    assert!(mailbox.receive(inbox, 1, &mail("a", 5, "Text")).is_some());
}

#[test]
fn an_interrupted_renumbering_goes_on_with_what_is_left() {
    let directory = tempfile::tempdir().expect("a directory");
    let path = directory.path().join("mail.sqlite3");
    let mailbox = Mailbox::with(MailStore::open(&path).expect("a store"), OWNER);
    let inbox = mailbox.folder(FolderRole::Inbox);
    let store = &mailbox.store;
    store.renew_uid_validity(inbox, 1).expect("a first number");
    // More than one portion.
    for uid in 1..=1200 {
        let id = mailbox.receive(inbox, uid, &mail(&uid.to_string(), 5, "Text"));
        mailbox.place(id.expect("a new message"), letter_core::Place::Ordinary);
    }
    rusqlite::Connection::open(&path)
        .and_then(|file| {
            file.execute_batch(
                "UPDATE folders SET uid_validity = 2, synced = 0, without_text = 0;
                 UPDATE messages SET uid = NULL, is_renumbered = 1;",
            )
        })
        .expect("the first step");
    assert!(mailbox.receive(inbox, 1, &mail("new", 5, "Text")).is_some());

    store.renew_uid_validity(inbox, 2).expect("the rest");

    assert_eq!(mailbox.list(MailScope::Folder(inbox)).len(), 1);
    let coverage = store.coverage(&mailbox.account).expect("a coverage");
    assert_eq!(coverage[0].local, 1);
}
