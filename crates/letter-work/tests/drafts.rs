//! Drafts on a real file: `DraftStore`.

use chrono::{DateTime, TimeDelta, Utc};
use letter_core::{AccountId, Address, MessageKey, PortError};
use letter_mail::{
    AttachedFile, Draft, DraftId, DraftStore, HtmlBody, InlineImage, Original, OriginalText,
    ServerCopy,
};
use letter_work::WorkStore;

fn at(minute: i64) -> DateTime<Utc> {
    let start: DateTime<Utc> = "2026-12-28T09:00:00Z".parse().expect("a date");
    start + TimeDelta::minutes(minute)
}

fn account() -> AccountId {
    AccountId::from_address("me@example.com")
}

fn design(id: &str) -> HtmlBody {
    HtmlBody {
        markup: format!("<img src=\"cid:{id}\">"),
        images: vec![InlineImage {
            content_id: id.into(),
            data: vec![1, 2, 3],
        }],
    }
}

fn full_draft() -> Draft {
    Draft {
        from: Some(Address::new("Sales", "sales@example.org")),
        to: Address::parse_list("Ann <ann@example.net>, bob@example.net"),
        cc: Address::parse_list("eve@example.net"),
        bcc: Address::parse_list("hidden@example.net"),
        subject: "Nabídka".into(),
        body: "Добрый день".into(),
        html: Some(design("mine")),
        signature: Some(String::new()),
        original: Some(Original::Forwarded(OriginalText {
            intro: "Ann wrote:".into(),
            text: "Hello".into(),
            html: Some(design("theirs")),
        })),
        in_reply_to: Some("a@example.net".into()),
        references: vec!["r@example.net".into(), "a@example.net".into()],
        files: vec![AttachedFile {
            name: "film.mp4".into(),
            data: vec![9; 3 * 1024 * 1024],
        }],
    }
}

fn copy(rfc_id: &str, uid: Option<u32>, changed_at: DateTime<Utc>) -> ServerCopy {
    ServerCopy {
        account: account(),
        rfc_id: rfc_id.into(),
        folder: "Drafts".into(),
        place: uid.map(|uid| (7, uid)),
        changed_at,
        digest: format!("digest of {rfc_id}"),
    }
}

fn changed_at(store: &WorkStore, id: DraftId) -> DateTime<Utc> {
    let draft = store.draft(id).expect("a store");
    draft.expect("the draft").changed_at
}

#[test]
fn a_draft_with_files_survives_the_end_of_the_program() {
    let folder = tempfile::tempdir().expect("a folder");
    let open = || {
        WorkStore::open(
            &folder.path().join("work.db"),
            &folder.path().join("copies"),
        )
        .expect("a store")
    };
    let parent = MessageKey::parse("id:00112233|me@example.com").expect("a key");
    let mut draft = full_draft();
    let id = open()
        .create(at(0), &account(), Some(&parent), &draft)
        .expect("a draft");

    // The text is saved without its files, as the editor does it.
    draft.subject = "Second".into();
    let mut text = draft.clone();
    text.take_files();
    open().save(id, at(1), &account(), &text).expect("saved");

    let store = open();
    let stored = store.draft(id).expect("a store").expect("the draft");
    assert_eq!(stored.content, draft);
    assert_eq!(store.answering(&parent).expect("a store"), Some(id));
    let list = store.drafts().expect("a list");
    assert_eq!(list[0].recipients.len(), 4);
    assert!(list[0].has_files && list[0].is_only_here);
}

#[test]
fn only_a_change_counts_and_it_counts_with_a_wrong_clock() {
    let store = WorkStore::in_memory().expect("a store");
    let mut draft = full_draft();
    let id = store.create(at(10), &account(), None, &draft).expect("id");

    store.save(id, at(11), &account(), &draft).expect("saved");
    let files = draft.clone().take_files();
    store.save_files(id, at(11), &files).expect("saved");
    assert_eq!(changed_at(&store, id), at(10));

    draft.body = "Changed".into();
    store.save(id, at(-60), &account(), &draft).expect("saved");
    assert!(changed_at(&store, id) > at(10));
    store.save_files(id, at(12), &files[1..]).expect("saved");
    assert_eq!(changed_at(&store, id), at(12));

    let missing = store.save(DraftId(99), at(12), &account(), &draft);
    assert!(matches!(missing, Err(PortError::NotFound(_))));
}

#[test]
fn a_draft_waits_for_an_upload_only_after_a_change() {
    let store = WorkStore::in_memory().expect("a store");
    let waiting = |account: &AccountId| store.waiting(account).expect("a store").len();
    let empty = Draft {
        body: " \n".into(),
        ..Draft::default()
    };
    store.create(at(0), &account(), None, &empty).expect("id");
    let mut draft = full_draft();
    let id = store.create(at(0), &account(), None, &draft).expect("id");
    assert_eq!(waiting(&account()), 1);

    store
        .save_copy(id, &copy("v1", None, at(0)))
        .expect("noted");
    assert_eq!(waiting(&account()), 1);
    store
        .save_copy(id, &copy("v1", Some(3), at(0)))
        .expect("noted");
    assert_eq!(waiting(&account()), 0);
    // Deleted on another device: it does not come back by itself.
    store.remove_copy(&account(), "v1").expect("removed");
    assert_eq!(waiting(&account()), 0);

    draft.body = "More".into();
    store.save(id, at(1), &account(), &draft).expect("saved");
    assert_eq!(waiting(&account()), 1);
    store
        .save_copy(id, &copy("v2", Some(4), at(1)))
        .expect("noted");

    // The other account has no copy, and the first one keeps a stale one.
    let other = AccountId::from_address("me@example.org");
    store.save(id, at(2), &other, &draft).expect("saved");
    assert_eq!((waiting(&account()), waiting(&other)), (0, 1));
    let moved = ServerCopy {
        account: other,
        ..copy("v3", Some(1), at(2))
    };
    store.save_copy(id, &moved).expect("noted");
    let copies = store.copies().expect("a store").remove(0);
    let outdated: Vec<_> = copies
        .outdated(at(2))
        .iter()
        .map(|old| &old.rfc_id)
        .collect();
    assert_eq!(outdated, ["v2"]);
}

#[test]
fn a_discarded_draft_can_be_brought_back_until_it_is_cleaned_up() {
    let store = WorkStore::in_memory().expect("a store");
    let id = store
        .create(at(0), &account(), None, &full_draft())
        .expect("a draft");
    store
        .save_copy(id, &copy("v1", Some(3), at(0)))
        .expect("noted");

    store.discard(id, at(1)).expect("discarded");
    assert!(store.drafts().expect("a list").is_empty());
    let copies = store.copies().expect("a store").remove(0);
    assert!(copies.outdated(at(0)).is_empty());
    assert_eq!(copies.outdated(at(1)).len(), 1);

    // Brought back while a round is removing the copy: it goes up again.
    assert!(DraftStore::restore(&store, id).expect("a store"));
    store.remove_copy(&account(), "v1").expect("removed");
    assert_eq!(store.waiting(&account()).expect("a store").len(), 1);

    store
        .save_copy(id, &copy("v2", Some(4), at(2)))
        .expect("noted");
    store.discard(id, at(3)).expect("discarded");
    // The server may still have the copy.
    assert_eq!(store.clean_up(at(9), at(2)).expect("a store"), 0);
    assert_eq!(store.clean_up(at(9), at(9)).expect("a store"), 1);
    assert!(!DraftStore::restore(&store, id).expect("a store"));
}
