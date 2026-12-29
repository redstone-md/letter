//! Drafts that are opened from the server's folder.

use letter_mail::{Address, Draft, FolderRole};

use super::{Desk, at, foreign, on_server};
use crate::support::Dovecot;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_draft_from_elsewhere_is_opened_and_replaced() {
    let server = Dovecot::start();
    let desk = Desk::new(server.port);
    let other = desk.write(0, "Makes the folder");
    desk.drafts.close(other);
    desk.run(0).await.expect("a round");
    desk.drafts
        .discard(other, at(0))
        .expect("a discarded draft");
    desk.run(1).await.expect("a round");
    server.deliver_to(
        ".Drafts",
        "1.phone.test",
        &foreign("p1@example.com", "Begun"),
    );
    assert_eq!(desk.listed().await, [(false, "Begun".into())]);
    let found = desk.mailbox.list(FolderRole::Drafts)[0].id;
    let (account, credential) = (&desk.mailbox.account, &desk.mailbox.credential);

    let adopt = || desk.drafts.adopt(account, credential, found, at(2));
    let id = adopt().await.expect("a draft");
    assert_eq!(adopt().await.expect("a draft"), id);

    let opened = desk.drafts.open(id).expect("a store").expect("the draft");
    let content = opened.content;
    assert_eq!(content.body, "Begun");
    assert_eq!(content.bcc, Address::parse_list("hidden@example.net"));
    assert_eq!(content.files[0].name, "plan.pdf");
    assert_eq!(content.files[0].data, b"PDF");
    desk.drafts.close(id);
    desk.run(3).await.expect("a round");
    assert_eq!(desk.listed().await, [(true, "Begun".into())]);
    assert_eq!(on_server(&server).await, ["Begun"]);

    let changed = Draft {
        body: "Finished".into(),
        ..content
    };
    desk.drafts
        .save(id, at(4), &account.id, &changed)
        .expect("a saved draft");
    desk.run(4).await.expect("a round");
    assert_eq!(on_server(&server).await, ["Finished"]);
    assert_eq!(desk.listed().await, [(true, "Finished".into())]);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn opening_our_moved_version_hides_no_newer_change() {
    let server = Dovecot::start();
    let desk = Desk::new(server.port);
    let id = desk.write(0, "First");
    desk.drafts.close(id);
    desk.run(0).await.expect("a round");
    desk.save(id, 1, "Newer");
    // Moved away and back on another device, it has another number.
    server.deliver_again(".Drafts");
    assert_eq!(
        desk.listed().await,
        [(false, "First".into()), (true, "Newer".into())]
    );
    let found = desk.mailbox.list(FolderRole::Drafts)[0].id;
    let (account, credential) = (&desk.mailbox.account, &desk.mailbox.credential);

    let opened = desk.drafts.adopt(account, credential, found, at(5)).await;

    assert_eq!(opened.expect("a draft"), id);
    desk.drafts.close(id);
    desk.run(6).await.expect("a round");
    assert_eq!(on_server(&server).await, ["Newer"]);
    assert_eq!(desk.listed().await, [(true, "Newer".into())]);
}
