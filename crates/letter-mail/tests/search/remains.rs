//! Searches beside changes, and what they find of mail that is gone.

use std::{
    collections::HashMap,
    sync::atomic::{AtomicBool, Ordering},
    thread,
};

use letter_accounts::AccountId;
use letter_mail::{FolderRole, MailStore, MessageState, SearchQuery};

use crate::archive::{Archive, OWNER, mail, with_file};

#[test]
fn words_of_deleted_mail_do_not_crowd_out_the_right_one() {
    let archive = Archive::new();
    archive.add(&mail("Invoice", 1, "Text"));
    for letter in 'k'..='z' {
        let wrong = mail(&format!("invoi{letter}e"), 2, "Text");
        archive.add_to(FolderRole::Archive, &wrong, MessageState::default());
    }
    let folder = archive
        .store
        .folder_with_role(&archive.account, FolderRole::Archive)
        .expect("a folder");
    let uids = archive.store.known_uids(folder.id).expect("numbers");
    for uid in &uids {
        let id = archive.store.id_of_uid(folder.id, *uid).expect("a store");
        let id = id.expect("a message");
        archive.store.set_seen(id, true).expect("a change");
    }
    archive
        .store
        .reconcile_flags(folder.id, &uids, &HashMap::new())
        .expect("a comparison");

    let results = archive.find("invoiae");

    assert_eq!(results.total, 1);
    assert_eq!(results.corrected[0].instead, ["invoice"]);
}

#[test]
fn an_answer_shows_one_state_while_mail_comes_and_goes() {
    let place = tempfile::tempdir().expect("a directory");
    let store = MailStore::open(&place.path().join("mail.db")).expect("a store");
    let account = AccountId::from_address(OWNER);
    let folder = store
        .save_folder(&account, "Sent", "Sent", FolderRole::Sent)
        .expect("a folder");
    let is_done = AtomicBool::new(false);
    let query = SearchQuery {
        words: vec!["bill".into()],
        ..SearchQuery::default()
    };

    thread::scope(|scope| {
        scope.spawn(|| {
            for uid in 1..=200 {
                let bill = mail(&format!("Bill {uid}"), 1, "Text");
                let state = MessageState {
                    uid: Some(uid),
                    ..MessageState::default()
                };
                store
                    .insert_message(&account, folder, &with_file(bill, "bill.pdf", ""), state)
                    .expect("a message");
                store
                    .reconcile_flags(folder, &[uid.saturating_sub(5)], &HashMap::new())
                    .expect("a comparison");
            }
            is_done.store(true, Ordering::Relaxed);
        });
        while !is_done.load(Ordering::Relaxed) {
            let results = store.find(&query, 50).expect("an answer");
            assert_eq!(results.messages.len() as u64, results.total);
            assert_eq!(results.files.len(), results.messages.len());
        }
    });
}

#[test]
fn no_word_of_a_removed_account_stays() {
    let place = tempfile::tempdir().expect("a directory");
    let path = place.path().join("mail.db");
    let store = MailStore::open(&path).expect("a store");
    let accounts = [OWNER, "other@example.com"].map(AccountId::from_address);
    for (account, text) in accounts.iter().zip(["Confidential", "Ordinary"]) {
        let folder = store
            .save_folder(account, "INBOX", "INBOX", FolderRole::Inbox)
            .expect("a folder");
        store
            .insert_message(
                account,
                folder,
                &mail("Both", 1, text),
                MessageState::default(),
            )
            .expect("a message");
    }

    store.remove_account(&accounts[0]).expect("a removal");

    let words: Vec<String> = rusqlite::Connection::open(&path)
        .expect("the file")
        .prepare("SELECT word FROM vocabulary")
        .expect("the table")
        .query_map([], |row| row.get(0))
        .expect("words")
        .collect::<Result<_, _>>()
        .expect("words");
    assert!(words.contains(&"ordinary".into()) && words.contains(&"both".into()));
    assert!(!words.contains(&"confidential".into()), "{words:?}");
}
