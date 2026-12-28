//! A program that ends between two steps of the way from the server to the
//! user.

use std::{sync::Arc, time::Duration};

use letter_core::PortError;
use letter_mail::{AnalysisRecord, Intake, Origin, PendingMessage, Placer};

use crate::support::{Mailbox, PASSWORD, ScriptedServer, letter, quick, soon};

const LIMIT: Duration = Duration::from_secs(20);

/// Comes as far as the step before the one that never happened.
#[derive(Clone, Copy, PartialEq)]
enum EndsBefore {
    Analysis,
    Alert,
}

impl Intake for EndsBefore {
    fn rule_version(&self) -> u32 {
        1
    }

    fn pending(&self, message: &PendingMessage, _: Origin) -> Result<AnalysisRecord, PortError> {
        // The bytes are at hand for whoever checks or keeps them.
        let raw = message.raw.as_deref().unwrap_or_default();
        assert!(
            raw.ends_with(b"Body of Ticket\r\n"),
            "the source is missing"
        );
        match self {
            Self::Analysis => Err(PortError::NotFound("a program".into())),
            Self::Alert => Ok(AnalysisRecord::default()),
        }
    }

    fn placed(&self, _: &PendingMessage, _: &AnalysisRecord, _: Origin) -> Result<(), PortError> {
        Err(PortError::NotFound("a program".into()))
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn new_mail_is_still_new_after_a_program_that_ended_too_early() {
    for end in [EndsBefore::Analysis, EndsBefore::Alert] {
        let server = ScriptedServer::start(vec![("", "INBOX", Vec::new())]).await;
        let mailbox = Mailbox::new(server.port, 1);
        mailbox.synchronize().await;
        server.deliver("INBOX", letter("t", "Ticket").replace('\n', "\r\n"));
        let running = mailbox.start_with(Arc::new(end), PASSWORD, quick());
        let store = &mailbox.store;
        let is_left = || match end {
            EndsBefore::Analysis => store.waiting(10).expect("a list").len() == 1,
            EndsBefore::Alert => store.unannounced(10).expect("a list").len() == 1,
        };
        soon("the program came so far", LIMIT, is_left).await;
        drop(running);

        let placer = Placer::new(store.clone(), mailbox.origins.clone());
        placer.catch_up(10).await.expect("the rest of the way");
        assert_eq!(mailbox.origins.of("Ticket"), [Origin::New]);
        // Once is enough.
        placer.catch_up(10).await.expect("nothing to do");
        assert_eq!(mailbox.origins.of("Ticket"), [Origin::New]);
    }
}
