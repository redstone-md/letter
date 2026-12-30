//! Mail that comes back from its kept source after the file was built anew.

use crate::mailbox::{Mailbox, OWNER, mail};
use letter_core::{MessageKey, Place};
use letter_mail::{FolderRole, MailStore, ReadStage};
use rusqlite::Connection;

#[test]
fn only_a_file_that_is_built_anew_lacks_kept_mail() {
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join("mail.sqlite3");
    let open = || MailStore::open(&path).expect("a store");
    let lacks = |store: &MailStore| store.lacks_kept_mail().expect("a look");
    let store = open();
    assert!(lacks(&store));
    store.has_kept_mail().expect("noted");
    drop(store);
    assert!(!lacks(&open()));

    // Nobody can go on with this layout, so all of its mail goes.
    let file = Connection::open(&path).expect("a file");
    file.pragma_update(None, "user_version", 11).expect("set");
    drop(file);
    assert!(lacks(&open()));
}

#[test]
fn a_mail_that_came_back_is_joined_to_the_servers_copy_or_counts_as_lost() {
    let mailbox = Mailbox::new();
    let store = &mailbox.store;
    let (gone, moved) = (mail("gone", 5, "Agreement"), mail("moved", 6, "Contract"));
    for message in [&gone, &moved, &moved] {
        let key = MessageKey::of(mailbox.account.clone(), &message.content);
        let back = store.put_back(&key, message, ReadStage::Complete);
        back.expect("put back");
    }
    let [gone, other] = mailbox.placed(Place::Unclear)[..] else {
        panic!("two mails");
    };
    // The server was not asked yet, whatever is decided meanwhile.
    mailbox.place(gone, Place::NeedsMe);
    assert!(!store.is_lost(gone).expect("a look"));

    let archive = mailbox.folder(FolderRole::Archive);
    assert_eq!(mailbox.receive(archive, 7, &moved), None);
    assert_eq!(store.confirm_losses(&mailbox.account).ok(), Some(1));

    assert!(store.is_lost(gone).expect("a look"));
    assert_eq!(store.message(gone).expect("a mail").body, "Agreement");
    let other = store.message(other).expect("a mail");
    assert_eq!((other.folder, other.state.uid), (archive, Some(7)));
    assert_eq!(other.account.as_str(), OWNER);
}
