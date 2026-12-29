use letter_mail::{FolderRole, MailChange, MessageSummary};

use super::desk::Desk;
use crate::support::{Gmail, letter};

#[tokio::test(flavor = "multi_thread")]
async fn gmail_loses_a_label_and_gets_all_of_them_back() {
    let server = Gmail::start().await;
    server.deliver(71, &["\\Inbox", "Bills"], &letter("a", "Invoice"), false);
    server.deliver(72, &["\\Inbox"], &letter("b", "Ticket"), false);
    server.deliver(73, &["\\Inbox"], &letter("c", "Stuck"), true);
    let desk = Desk::new(server.port);
    desk.mailbox.synchronize().await;
    let ids = desk.ids(FolderRole::Inbox);
    assert_eq!(ids.len(), 3);
    let (inbox, both) = (
        Some(vec!["\\Inbox".to_owned()]),
        Some(vec!["Bills".to_owned(), "\\Inbox".to_owned()]),
    );

    // One that the server refuses does not keep the others from going.
    let archived = desk.begin(MailChange::Move(FolderRole::Archive), &ids);
    desk.run_to_the_end().await;
    let tally = desk.tally(archived);
    assert_eq!((tally.done, tally.refused), (2, 1));
    assert_eq!(server.labels(71), Some(vec!["Bills".to_owned()]));
    assert_eq!(server.labels(72), Some(Vec::new()));
    assert_eq!(server.labels(73), inbox);
    let left = desk.rows(FolderRole::Inbox);
    assert!(left.len() == 1 && left[0].0 == "Stuck", "{left:?}");

    desk.jobs.undo(archived).expect("an undo");
    assert_eq!(desk.rows(FolderRole::Inbox).len(), 3);
    desk.run_to_the_end().await;
    assert_eq!(
        (server.labels(71), server.labels(72)),
        (both.clone(), inbox)
    );
    desk.mailbox.synchronize().await;
    assert_eq!(desk.rows(FolderRole::Inbox).len(), 3);

    // The trash takes every label off, and the way back puts them on again.
    let named = |row: &&MessageSummary| row.subject == "Invoice";
    let rows = desk.mailbox.list(FolderRole::Inbox);
    let invoice = rows.iter().find(named).expect("a message");
    let trashed = desk.begin(MailChange::Move(FolderRole::Trash), &[invoice.id]);
    desk.run_to_the_end().await;
    assert_eq!(server.labels(71), None);
    let copies = desk.mailbox.store.ids_of(&invoice.key).expect("copies");
    assert_eq!(copies.len(), 1, "no copy tells of a deletion elsewhere");
    desk.jobs.undo(trashed).expect("an undo");
    desk.run_to_the_end().await;
    assert_eq!(server.labels(71), both);
    desk.mailbox.synchronize().await;
    assert_eq!(desk.rows(FolderRole::Inbox).len(), 3);
    assert!(desk.rows(FolderRole::Trash).is_empty());
}
