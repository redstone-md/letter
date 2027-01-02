//! Whole dry runs against a real server. All mail is invented. Start with
//! `cargo test -p letter-app dry_run -- --ignored` as root.

use std::{sync::Arc, time::Duration};

use letter_accounts::{
    Account, AccountRepository, Endpoint, MemorySecretStore, SecretKey, SecretStore, Security,
};
use letter_attention::Party;
use letter_core::AppPaths;
use letter_mail::{FolderRole, MailScope, Received};
use letter_settings::Settings;
use tempfile::TempDir;
use tokio::runtime::Handle;

use self::{
    mail::{STRANGER, TICKET, deliver_all},
    server::{PASSWORD, Recorded, USER},
};
use super::{
    engine::{Ended, Engine, Outcome},
    findings::{Findings, Reach},
    report::{Detail, Problems, page},
    scratch::Scratch,
};
use crate::app::gateway::MailGateway;

mod mail;
mod server;

const LOCKED: &str = "locked@letter.test";
/// Letter as its user left it, and the scratch home of a run.
struct Bench {
    own: TempDir,
    scratch: Scratch,
    engine: Engine,
    mailboxes: Vec<Account>,
}

impl Bench {
    /// One mailbox that can be read, and one whose password was changed.
    fn new(server: &Recorded) -> Self {
        let own = tempfile::tempdir().expect("a home");
        let paths = AppPaths::rooted(own.path());
        let accounts = AccountRepository::new(paths.accounts_file());
        let secrets = MemorySecretStore::default();
        for (address, password) in [(USER, PASSWORD), (LOCKED, "changed since")] {
            let endpoint = Endpoint::new("127.0.0.1", server.port(), Security::Plain, address);
            let mut account =
                Account::new("Mira", address, endpoint.clone(), endpoint).expect("an account");
            account.result_servers = vec!["mx.letter.test".into()];
            let key = SecretKey::account(&account.id);
            secrets.set(&key, password.into()).expect("a password");
            accounts.save(account).expect("saved");
        }
        let scratch = Scratch::take(&paths).expect("a scratch home");
        let mailboxes = accounts.list().expect("the accounts");
        let engine = Engine::new(
            scratch.paths.clone(),
            &Settings::default(),
            Arc::new(secrets),
            &mailboxes,
            &Handle::current(),
        );
        Self {
            own,
            scratch,
            engine: engine.expect("an engine"),
            mailboxes,
        }
    }

    fn own_paths(&self) -> AppPaths {
        AppPaths::rooted(self.own.path())
    }

    async fn read(&self) -> Outcome {
        let limit = Duration::from_secs(60);
        let never = std::future::pending();
        self.engine
            .read(&self.mailboxes, limit, never, |_| {})
            .await
    }

    fn findings(&self, ended: Ended) -> Findings {
        Findings::gather(&self.engine, &self.mailboxes, Some(ended)).expect("findings")
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_dry_run_finds_the_ticket_and_leaves_the_server_as_it_was() {
    let server = Recorded::start();
    deliver_all(&server);
    let before = server.state();
    let bench = Bench::new(&server);
    let accounts = std::fs::read(bench.own_paths().accounts_file()).expect("the accounts file");

    let outcome = bench.read().await;

    assert_eq!(outcome.ended, Ended::Complete);
    assert_eq!(outcome.balance.missing(), 0);
    assert_eq!(outcome.faults, Vec::<String>::new());
    assert_eq!(server.state(), before);
    server.assert_only_read();

    let findings = bench.findings(outcome.ended);
    let is_host = |party: &Party| matches!(party, Party::Organisation(id) if id.as_str() == "host-nord.example");
    // Nobody wrote that the attack is over, so the watch asks about it.
    let titles: Vec<_> = findings.cases.iter().map(|case| &case.title).collect();
    assert_eq!(titles, [TICKET, "Attack on web-1"]);
    assert!(is_host(&findings.cases[0].party));
    // The locked one comes first and says why.
    assert_eq!(findings.mailboxes[0].account.address, LOCKED);
    assert_eq!(findings.mailboxes[0].reach, Reach::NotRead);
    assert_eq!(findings.mailboxes[1].reach, Reach::Whole);
    assert_eq!(findings.mailboxes[1].names.seen[0].0, "mx.letter.test");
    let unclear = &findings.unclear;
    assert!(unclear.mails.iter().any(|mail| mail.address == STRANGER));
    let lines: usize = unclear.days.iter().map(|day| day.lines).sum();
    assert!(lines > 0 && lines <= unclear.mails.len());
    assert_eq!(unclear.days.iter().map(|day| day.cases).sum::<usize>(), 2);
    assert!(findings.cost.tally.first_find.is_some());
    assert!(findings.cost.downloaded > 0 && findings.cost.mail_file > 0);

    // Nothing of the mail stays in Letter, whose own files are as before.
    assert_eq!(
        std::fs::read(bench.own_paths().accounts_file()).expect("the file"),
        accounts
    );
    let home = bench.scratch.paths.mail_database();
    let own = bench.own_paths();
    drop((bench.engine, bench.scratch));
    assert!(!home.exists() && !own.mail_database().exists() && !own.work_database().exists());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn the_report_repeats_mail_only_when_asked() {
    let server = Recorded::start();
    deliver_all(&server);
    let bench = Bench::new(&server);
    let outcome = bench.read().await;
    let mut findings = bench.findings(outcome.ended);

    let names = page(&findings, &Problems::default(), Detail::Names);
    findings.ended = Some(Ended::Failed);
    let problems = Problems {
        missing: 2,
        left: 12,
        faults: vec!["the disk is full".into()],
    };
    let text = page(&findings, &problems, Detail::Text);

    assert!(names.contains("Host Nord") && names.contains(LOCKED));
    assert!(!names.contains(TICKET) && !names.contains("may be locked"));
    assert!(!names.contains("What went wrong") && text.contains("the disk is full"));
    assert!(text.contains("12 mails were not judged a second time"));
    assert!(text.contains(TICKET) && text.contains("may be locked"));
    for page in [&names, &text] {
        // A stranger calls himself `<img src=…>`.
        assert!(!page.contains("<img") && page.contains("&lt;img"));
        assert!(!page.contains("dry_run."), "a text is missing");
    }
}

/// Reported by a user: one empty mail, and the whole mailbox counted as "not
/// read to the end".
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_mailbox_with_an_empty_mail_is_read_except_for_that_one() {
    let server = Recorded::start();
    deliver_all(&server);
    server.deliver("INBOX", chrono::Utc::now(), "");
    let bench = Bench::new(&server);
    let outcome = bench.read().await;
    let findings = bench.findings(outcome.ended);

    assert_eq!(findings.mailboxes[1].reach, Reach::ButDamaged);
    assert_eq!((findings.damaged(), findings.read_mailboxes()), (1, 1));
    let page = page(&findings, &Problems::default(), Detail::Names);
    assert!(page.contains("read, except 1 damaged mail"), "{page}");
    assert!(!page.contains("Not read to the end"));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn no_change_reaches_the_server() {
    let server = Recorded::start();
    deliver_all(&server);
    let bench = Bench::new(&server);
    bench.read().await;
    let before = server.state();
    let account = bench.mailboxes.iter().find(|it| it.address == USER);
    let account = account.expect("the mailbox");
    let inbox = MailScope::Role {
        account: Some(account.id.clone()),
        role: FolderRole::Inbox,
    };
    let id = bench.engine.store.list(&inbox, 1).expect("a list")[0].id;
    let gateway = bench.engine.gateway();

    let refused = gateway
        .restore_to_inbox(
            account,
            b"Subject: a

b",
        )
        .await;

    assert!(refused.is_err());
    let source = gateway.source(account, id, &Received::default()).await;
    assert!(source.is_ok());
    assert_eq!(server.state(), before);
    server.assert_only_read();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_run_that_is_stopped_still_tells_what_it_found() {
    let server = Recorded::start();
    deliver_all(&server);
    let bench = Bench::new(&server);
    let store = bench.engine.store.clone();
    let has_mail = async {
        while store.received().expect("a count") == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    let limit = Duration::from_secs(60);

    let outcome = bench.engine.read(&bench.mailboxes, limit, has_mail, |_| {});
    let outcome = outcome.await;

    assert_eq!(outcome.ended, Ended::Stopped);
    let findings = bench.findings(outcome.ended);
    let placed: u64 = findings.places.iter().map(|count| count.total).sum();
    assert!(placed > 0);
    assert_eq!(outcome.balance.missing(), 0);
}
