mod adopted;
mod refusals;

use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use letter_mail::{
    Address, AttachedFile, Draft, DraftId, DraftNews, DraftReport, DraftStore, Drafts, FolderRole,
    ListedDraft, MailError, ServerCopy,
};
use letter_work::WorkStore;

use crate::support::{Dovecot, Mailbox, Proxy, USER, letter, quick};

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
                ListedDraft::Elsewhere(message, _) => (false, message.preview),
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
    let uploaded = DraftReport {
        has_uploaded: true,
        ..DraftReport::default()
    };
    assert_eq!(desk.run(4).await.expect("a round"), uploaded);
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
async fn only_our_own_versions_are_removed_wherever_a_list_points() {
    let server = Dovecot::start();
    let desk = Desk::new(server.port);
    let id = desk.write(0, "Mine");
    desk.drafts.close(id);
    desk.run(0).await.expect("a round");
    server.deliver("1.a.test", &letter("a", "A mail"));
    server.deliver_to(
        ".Drafts",
        "1.phone.test",
        &foreign("p@example.com", "Theirs"),
    );
    let numbering = server.administer(&["mailbox", "status"], &["uidvalidity", "INBOX"]);
    let numbering = numbering.trim().rsplit('=').next().map(str::parse);
    let copies = desk.work.copies().expect("a store").remove(0).copies;
    let (validity, uid) = copies[0].place.expect("a place");
    for (folder, place) in [
        (
            "INBOX",
            (numbering.expect("a number").expect("a number"), 1),
        ),
        ("Drafts", (validity, uid + 1)),
    ] {
        let copy = ServerCopy {
            rfc_id: format!("{folder}@example.com"),
            folder: folder.into(),
            place: Some(place),
            ..copies[0].clone()
        };
        desk.work.save_copy(id, &copy).expect("a saved copy");
    }

    desk.drafts.discard(id, at(1)).expect("a discarded draft");
    desk.run(5).await.expect("a round");

    assert_eq!(on_server(&server).await, ["Theirs"]);
    assert_eq!(server.uids("INBOX", "ALL"), [1]);
    assert!(desk.work.copies().expect("a store").is_empty());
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
