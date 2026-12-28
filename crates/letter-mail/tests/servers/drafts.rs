use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use letter_mail::{
    Address, AttachedFile, Draft, DraftId, DraftNews, DraftReport, DraftStore, Drafts, FolderRole,
    ListedDraft, MailError,
};
use letter_work::WorkStore;

use crate::support::{Dovecot, MailLayout, Mailbox, Proxy, USER, quick};

/// One computer with its drafts.
struct Desk {
    mailbox: Mailbox,
    work: Arc<WorkStore>,
    drafts: Drafts,
}

impl Desk {
    fn new(port: u16) -> Self {
        let mailbox = Mailbox::new(port, 1);
        let work = Arc::new(WorkStore::in_memory().expect("a store"));
        let patience = quick().patience;
        Self {
            drafts: Drafts::with_patience(mailbox.store.clone(), work.clone(), patience),
            mailbox,
            work,
        }
    }

    fn write(&self, minute: i64, body: &str) -> DraftId {
        self.drafts
            .create(at(minute), &self.mailbox.account.id, None, &draft(body))
            .expect("a draft")
    }

    fn save(&self, id: DraftId, minute: i64, body: &str) {
        self.drafts
            .save(id, at(minute), &self.mailbox.account.id, &draft(body))
            .expect("a saved draft");
    }

    fn body(&self, id: DraftId) -> String {
        let draft = self.work.draft(id).expect("a store");
        draft.expect("the draft").content.body
    }

    async fn run(&self, minute: i64) -> Result<DraftReport, MailError> {
        let (account, credential) = (&self.mailbox.account, &self.mailbox.credential);
        self.drafts.run(account, credential, at(minute)).await
    }

    /// The list as the user sees it: whether each entry is ours, and its text.
    async fn listed(&self) -> Vec<(bool, String)> {
        self.mailbox.synchronize().await;
        let list = self.drafts.list(100).expect("a list");
        let mut entries: Vec<_> = list
            .into_iter()
            .map(|draft| match draft {
                ListedDraft::Here(draft) => (true, draft.preview),
                ListedDraft::Elsewhere(message) => (false, message.preview),
            })
            .collect();
        entries.sort();
        entries
    }
}

fn at(minute: i64) -> DateTime<Utc> {
    let start: DateTime<Utc> = "2026-12-28T09:00:00Z".parse().expect("a date");
    start + TimeDelta::minutes(minute)
}

fn draft(body: &str) -> Draft {
    Draft {
        to: Address::parse_list("ann@example.net"),
        bcc: Address::parse_list("hidden@example.net"),
        subject: "Offer".into(),
        body: body.into(),
        ..Draft::default()
    }
}

/// The drafts that any other program sees on the server.
async fn on_server(server: &Dovecot) -> Vec<String> {
    let device = Mailbox::new(server.port, 1);
    device.synchronize().await;
    let mut bodies: Vec<String> = device
        .list(FolderRole::Drafts)
        .into_iter()
        .map(|found| device.store.message(found.id).expect("a message").body)
        .collect();
    bodies.sort();
    bodies
}

fn foreign(id: &str, body: &str) -> String {
    format!(
        "From: {USER}\nTo: ann@example.net\nBcc: hidden@example.net\nMessage-ID: <{id}>\n\
         Date: Mon, 28 Dec 2026 08:30:00 +0000\nSubject: Offer\nMIME-Version: 1.0\n\
         Content-Type: multipart/mixed; boundary=b\n\n--b\nContent-Type: text/plain\n\n{body}\n\
         --b\nContent-Type: application/pdf; name=plan.pdf\n\
         Content-Disposition: attachment; filename=plan.pdf\n\nPDF\n--b--\n"
    )
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn the_server_holds_one_copy_without_the_large_file() {
    let server = Dovecot::start();
    let desk = Desk::new(server.port);
    let id = desk.write(0, "First");
    let film = AttachedFile {
        name: "film.mp4".into(),
        data: vec![7; 20 * 1024 * 1024],
    };
    let mut with_film = Draft {
        files: vec![film.clone()],
        ..draft("First")
    };
    desk.drafts
        .save_files(id, at(0), &with_film.take_files())
        .expect("a saved file");

    // Somebody is typing.
    let report = desk.run(1).await.expect("a round");
    assert_eq!(report.next, Some(at(2) + TimeDelta::milliseconds(1)));
    assert!(on_server(&server).await.is_empty());

    desk.run(3).await.expect("a round");
    assert_eq!(on_server(&server).await, ["First"]);
    let device = Mailbox::new(server.port, 1);
    device.synchronize().await;
    let copy = &device.list(FolderRole::Drafts)[0];
    assert!(copy.state.seen && !copy.has_attachments);
    let stored = desk.work.draft(id).expect("a store").expect("the draft");
    assert_eq!(stored.files_kept_here().collect::<Vec<_>>(), ["film.mp4"]);
    assert_eq!(stored.content.files, [film]);

    desk.save(id, 4, "Second");
    desk.drafts.close(id);
    assert_eq!(desk.run(4).await.expect("a round"), DraftReport::default());
    assert_eq!(on_server(&server).await, ["Second"]);
    assert_eq!(desk.listed().await, [(true, "Second".into())]);

    desk.drafts.discard(id, at(5)).expect("a discarded draft");
    assert_eq!(desk.run(5).await.expect("a round").next, Some(at(6)));
    assert_eq!(on_server(&server).await, ["Second"]);
    desk.run(6).await.expect("a round");
    assert!(on_server(&server).await.is_empty());

    // Undone late: it goes up again.
    assert!(desk.drafts.restore(id).expect("a store"));
    desk.run(7).await.expect("a round");
    assert_eq!(on_server(&server).await, ["Second"]);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_draft_changed_in_both_places_is_kept_twice() {
    let server = Dovecot::start();
    let desk = Desk::new(server.port);
    let id = desk.write(0, "Mine");
    desk.drafts.close(id);
    desk.run(0).await.expect("a round");
    let stored = desk.work.draft(id).expect("a store").expect("the draft");
    let rfc_id = stored.copies[0].rfc_id.clone();

    // Another program replaces the copy and keeps its Message-ID.
    server.empty_folder(".Drafts");
    server.deliver_to(".Drafts", "1.phone.test", &foreign(&rfc_id, "Theirs"));
    let both = [(false, "Theirs".to_owned()), (true, "Mine".to_owned())];
    assert_eq!(desk.listed().await, both);

    desk.save(id, 1, "Mine, longer");
    let report = desk.run(1).await.expect("a round");

    assert_eq!(report.news, [DraftNews::CopyGone(id)]);
    assert_eq!(on_server(&server).await, ["Mine, longer", "Theirs"]);
    assert_eq!(
        desk.listed().await,
        [(false, "Theirs".into()), (true, "Mine, longer".into())]
    );

    // Without a change here, a deletion elsewhere is not undone.
    server.empty_folder(".Drafts");
    let report = desk.run(90).await.expect("a round");
    assert_eq!(report.news, [DraftNews::CopyGone(id)]);
    assert!(on_server(&server).await.is_empty());
    assert_eq!(desk.body(id), "Mine, longer");
    assert!(desk.work.drafts().expect("a list")[0].is_only_here);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_line_that_breaks_at_any_point_leaves_one_copy() {
    let server = Dovecot::start();
    let proxy = Proxy::before(server.port).await;
    let desk = Desk::new(proxy.port);
    let id = desk.write(0, "Version 0");
    desk.drafts.close(id);
    desk.run(0).await.expect("a round");

    let mut breaks = 0;
    for minute in 1.. {
        let text = format!("Version {minute}");
        desk.save(id, minute, &text);
        proxy.break_after(minute.unsigned_abs() * 60);
        let first = desk.run(minute).await;
        if !proxy.has_broken() {
            first.expect("a round");
            break;
        }
        breaks += 1;
        let second = desk.run(minute).await.expect("a round");
        assert_eq!(second.news, [], "broken after {minute} steps");
        assert_eq!(on_server(&server).await, [text]);
    }
    assert!(breaks > 10, "only {breaks} breaks");
}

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
