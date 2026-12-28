//! What became of a message is known although the disk was full.

#[path = "support/post.rs"]
mod post;
#[path = "support/sink.rs"]
mod sink;

use std::sync::Arc;

use letter_accounts::{Account, Endpoint, Security};
use letter_mail::{MailStore, OutgoingState, PostRoom, SendResult};
use letter_work::WorkStore;
use rusqlite::Connection;

use post::{at_once, credentials, draft, entry};
use sink::SmtpSink;

#[tokio::test(flavor = "multi_thread")]
async fn a_result_that_could_not_be_written_is_written_later() {
    let server = SmtpSink::start().await;
    server.answer("MAIL", "451 try later");
    let endpoint = |port| Endpoint::new("127.0.0.1", port, Security::Plain, "me@example.com");
    let account = Account::new("Me", "me@example.com", endpoint(1), endpoint(server.port));
    let account = account.expect("an account");
    let folder = tempfile::tempdir().expect("a folder");
    let file = folder.path().join("work.db");
    let log = Arc::new(WorkStore::open(&file, &folder.path().join("copies")).expect("a log"));
    let store = Arc::new(MailStore::in_memory().expect("a store"));
    let room = PostRoom::new(store, log.clone());
    let id = room.post(&account, &draft(), at_once()).expect("an entry");
    let disk = Connection::open(&file).expect("the log");
    disk.execute_batch(
        "CREATE TRIGGER full BEFORE UPDATE OF result ON outbox
         BEGIN SELECT RAISE(ABORT, 'full'); END",
    )
    .expect("a fault");

    let secrets = credentials(&account, "secret");
    let accounts = std::slice::from_ref(&account);
    room.run(accounts, &secrets).await.expect_err("a full disk");
    assert_eq!(entry(&log, id).state, OutgoingState::Sending);

    disk.execute_batch("DROP TRIGGER full").expect("a repair");
    room.run(accounts, &secrets).await.expect("a run");
    let known = entry(&log, id);
    assert_eq!(known.state, OutgoingState::Held);
    assert!(matches!(known.result, Some(SendResult::NotNow { .. })));
    assert!(server.taken().is_empty());
    assert!(room.recall(id).expect("a recall").is_some());
}
