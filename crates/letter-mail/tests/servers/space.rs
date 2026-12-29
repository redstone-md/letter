use std::time::Duration;

use letter_mail::{HealthLog, MailboxSpace, SpaceLevel};

use crate::support::{Dovecot, MailLayout, Mailbox, PASSWORD, ScriptedServer, letter, quick, soon};

const LIMIT: Duration = Duration::from_secs(30);

async fn measured(server: &Dovecot) -> MailboxSpace {
    let mailbox = Mailbox::new(server.port, 1);
    let _running = mailbox.start(PASSWORD, quick());
    let space = || {
        let space = mailbox.health.space(&mailbox.account.id);
        space.expect("the space")
    };
    soon("the space is measured", LIMIT, || space().is_some()).await;
    space().expect("a measurement")
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_mailbox_that_is_nearly_full_says_so() {
    let quotas = "mail_plugins = quota\n\
                  protocol imap {\n  mail_plugins = quota imap_quota\n}\n\
                  plugin {\n  quota = count:User quota\n  quota_vsizes = yes\n\
                  quota_rule = *:storage=100M:messages=10\n}\n";
    let server = Dovecot::with(MailLayout::Maildir, quotas);
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;
    for number in 0..9 {
        let id = number.to_string();
        server.deliver(&format!("{id}.a.test"), &letter(&id, "Fills the mailbox"));
    }
    mailbox.synchronize().await;

    let space = measured(&server).await;

    let messages = space.messages.expect("a limit of messages");
    assert_eq!((messages.used, messages.limit), (9, 10));
    assert_eq!(
        space.bytes.map(|bytes| bytes.limit),
        Some(100 * 1024 * 1024)
    );
    assert_eq!(space.level(), SpaceLevel::Warning);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_server_without_limits_leaves_the_level_unknown() {
    let space = measured(&Dovecot::start()).await;

    assert_eq!(space.level(), SpaceLevel::Unknown);
}

#[tokio::test]
async fn an_answer_that_nobody_can_read_leaves_the_level_unknown() {
    let server = ScriptedServer::start(vec![("", "INBOX", Vec::new())]).await;
    server.answer_quota("* QUOTA \"\" (STORAGE 10 -1)\r\n");
    let mailbox = Mailbox::new(server.port, 1);
    let _running = mailbox.start(PASSWORD, quick());
    let space = || {
        mailbox
            .health
            .space(&mailbox.account.id)
            .expect("the space")
    };
    soon("the space is measured", LIMIT, || space().is_some()).await;
    assert_eq!(
        space().map(|space| space.level()),
        Some(SpaceLevel::Unknown)
    );

    let passes = || server.count_of("EXAMINE");
    let before = passes();
    soon("three more passes", LIMIT, || passes() > before + 3).await;
    assert_eq!(server.count_of("GETQUOTAROOT"), 1);
}
