//! Servers that take no drafts.

use letter_mail::{DraftNews, DraftReport, DraftStore};

use super::{Desk, on_server};
use crate::support::{Dovecot, MailLayout};

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_server_that_cannot_replace_a_copy_gets_none() {
    let server = Dovecot::with(
        MailLayout::Maildir,
        "protocol imap {\n  imap_capability = IMAP4rev1 IDLE MOVE\n}\n",
    );
    let desk = Desk::new(server.port);
    let id = desk.write(0, "Only here");
    desk.drafts.close(id);

    let report = desk.run(0).await.expect("a round");
    let account = desk.mailbox.account.id.clone();
    assert_eq!(report.news, [DraftNews::AccountKeepsNone(account)]);
    desk.save(id, 1, "Still only here");
    // Said once.
    assert_eq!(desk.run(1).await.expect("a round"), DraftReport::default());

    assert!(on_server(&server).await.is_empty());
    let list = desk.work.drafts().expect("a list");
    assert!(list[0].is_only_here && list[0].preview == "Still only here");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_server_that_refuses_the_folder_is_told_about_once() {
    // It accepts folders only below a prefix that it does not list yet.
    let server = Dovecot::with(
        MailLayout::Maildir,
        "namespace inbox {\n  prefix = Mail/\n  separator = /\n}\n",
    );
    let desk = Desk::new(server.port);
    let id = desk.write(0, "Only here");
    desk.drafts.close(id);

    let report = desk.run(0).await.expect("a round");
    let is_refused =
        |news: &DraftNews| matches!(news, DraftNews::Refused { draft, .. } if *draft == id);
    assert!(
        matches!(&report.news[..], [news] if is_refused(news)),
        "{report:?}"
    );
    assert_eq!(desk.run(1).await.expect("a round"), DraftReport::default());
    assert!(desk.work.drafts().expect("a list")[0].is_only_here);
}
