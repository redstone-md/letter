//! What a search could not look at, and how much it counts.

use chrono::TimeDelta;
use letter_accounts::AccountId;
use letter_mail::{Chip, FolderRole, MessageState, ReadStage, RemoteCounts};

use crate::archive::{Archive, days_ago, headers_only, mail};

#[test]
fn an_answer_says_what_was_not_searched() {
    let archive = Archive::new();
    let compared = days_ago(2);
    archive.add(&mail("New", 1, "Complete"));
    archive.add_to(FolderRole::Inbox, &mail("Old", 50, ""), headers_only());
    archive.add_to(FolderRole::Inbox, &mail("Older", 90, ""), headers_only());
    let excerpt = MessageState {
        stage: ReadStage::Excerpt,
        ..MessageState::default()
    };
    archive.add_to(FolderRole::Archive, &mail("Long", 70, "Begin"), excerpt);
    let inbox = archive
        .store
        .folder_with_role(&archive.account, FolderRole::Inbox)
        .expect("a folder");
    let counts = RemoteCounts {
        total: 10,
        compared_at: Some(compared),
        ..RemoteCounts::default()
    };
    archive
        .store
        .save_remote_counts(inbox.id, &counts)
        .expect("counts");
    let whole = AccountId::from_address("whole@example.com");
    archive.add_for(
        &whole,
        FolderRole::Inbox,
        &mail("Here", 3, "Text"),
        MessageState::default(),
    );

    // Also without a result, and without the other account.
    let reach = archive
        .with_chips([
            Chip::Account(archive.account.clone()),
            Chip::To("nobody".into()),
        ])
        .reach;
    let [reach] = reach.as_slice() else {
        panic!("{reach:?}");
    };

    let near = |date: Option<chrono::DateTime<chrono::Utc>>, days| {
        date.is_some_and(|date| (date - days_ago(days)).abs() < TimeDelta::minutes(1))
    };
    assert_eq!(reach.account, archive.account);
    assert_eq!((reach.missing, reach.cut), (7, 1));
    assert_eq!(reach.only_headers, [(FolderRole::Inbox, 2)]);
    // The one of 70 days ago has a part of its text.
    assert!(reach.texts_since.is_none() && near(reach.oldest, 90));
    assert!(near(reach.compared_at, 2) && !reach.is_complete());

    let all = archive.find("text").reach;
    assert_eq!(all.len(), 2);
    // Its server was never asked, so nobody knows what is missing.
    assert_eq!((all[1].texts_since, all[1].compared_at), (None, None));
    assert!(!all[1].is_complete());
}

/// Sent mail without its text must not make the texts of the inbox unknown.
#[test]
fn a_date_parts_the_texts_only_where_nothing_older_has_one() {
    let archive = Archive::new();
    archive.add(&mail("New", 1, "Text"));
    archive.add_to(FolderRole::Inbox, &mail("Older", 60, ""), headers_only());
    let since = |archive: &Archive| {
        let reach = archive.find("new").reach.remove(0);
        (reach.texts_since.is_some(), reach.only_headers)
    };
    assert_eq!(since(&archive), (true, vec![(FolderRole::Inbox, 1)]));

    for days in [2, 3] {
        archive.add_to(FolderRole::Sent, &mail("Mine", days, ""), headers_only());
    }
    archive.add(&mail("Old", 30, "Text"));
    let folders = vec![(FolderRole::Sent, 2), (FolderRole::Inbox, 1)];
    assert_eq!(since(&archive), (false, folders));
}

#[test]
fn a_folder_that_was_never_compared_is_not_passed_over() {
    let archive = Archive::new();
    archive.add(&mail("New", 1, "Text"));
    let store = &archive.store;
    let compare = |role| {
        let folder = store
            .folder_with_role(&archive.account, role)
            .expect("a folder");
        let counts = RemoteCounts {
            total: u64::from(role == FolderRole::Inbox),
            compared_at: Some(days_ago(0)),
            ..RemoteCounts::default()
        };
        store
            .save_remote_counts(folder.id, &counts)
            .expect("counts");
    };
    store
        .save_folder(&archive.account, "Old", "Old", FolderRole::Archive)
        .expect("a folder");

    compare(FolderRole::Inbox);
    let reach = &archive.find("new").reach[0];
    assert_eq!((reach.missing, reach.folders_not_compared), (0, 1));
    assert!(!reach.is_complete());

    compare(FolderRole::Archive);
    assert!(archive.find("new").reach[0].is_complete());
}

#[test]
fn counting_ends_early_and_says_so() {
    let archive = Archive::new();
    for minute in 0..5_001 {
        let mut notice = mail(&format!("Notice {minute}"), 1, "");
        notice.arrival.at = Some(days_ago(1) - TimeDelta::minutes(minute));
        archive.add(&notice);
    }

    let results = archive.find("notice");

    assert_eq!((results.total, results.has_more), (5_000, true));
    assert_eq!(results.messages.len(), 100);
    assert_eq!(results.accounts, std::slice::from_ref(&archive.account));
}
