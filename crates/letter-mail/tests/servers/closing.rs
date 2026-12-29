//! A server that closes further connections and does not say why.

use std::time::Duration;

use chrono::Utc;
use letter_mail::{AccountState, SyncEvent};

use crate::support::{Mailbox, PASSWORD, Proxy, ScriptedServer, letter, quick, soon};

const LIMIT: Duration = Duration::from_secs(20);

fn mails(count: usize) -> Vec<String> {
    let mail = |number| letter(&format!("m{number}"), "Old").replace('\n', "\r\n");
    (0..count).map(mail).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn history_is_read_over_the_first_connection_when_others_are_closed() {
    let server = ScriptedServer::start(vec![("", "INBOX", mails(300))]).await;
    let line = Proxy::before(server.port).await;
    line.allow(1);
    let mailbox = Mailbox::new(line.port, 1);
    let _running = mailbox.start(PASSWORD, quick());

    let is_ready = || {
        let state = AccountState::of(&mailbox.health.all(), mailbox.events.progress(), Utc::now());
        // The store is asked last: it may have filled up meanwhile.
        let is_ready = state == AccountState::Current;
        assert!(
            !is_ready || mailbox.numbers() == (300, 300),
            "called ready with {:?}",
            mailbox.numbers()
        );
        is_ready
    };
    soon("the old mail is here", LIMIT, is_ready).await;
    let is_told = |event: &SyncEvent| matches!(event, SyncEvent::SingleConnection(_));
    assert_eq!(mailbox.events.count(is_told), 1);
}
