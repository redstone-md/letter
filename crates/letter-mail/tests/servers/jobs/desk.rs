use std::{sync::Arc, time::Duration};

use chrono::Utc;
use letter_mail::{
    Departure, FolderRole, JobId, JobLog, JobOrigin, JobTally, Jobs, MailChange, MailScope,
    MessageId, StepId,
};
use letter_work::WorkStore;

use crate::support::{Dovecot, Mailbox, letter, quick};

/// A mailbox with the jobs of a running program.
pub struct Desk {
    pub mailbox: Mailbox,
    pub log: Arc<WorkStore>,
    pub jobs: Jobs,
}

impl Desk {
    pub fn new(port: u16) -> Self {
        Self::with_log(port, WorkStore::in_memory().expect("a log"))
    }

    pub fn with_log(port: u16, log: WorkStore) -> Self {
        let mailbox = Mailbox::new(port, 1);
        let log = Arc::new(log);
        let jobs = Self::start(&mailbox, &log);
        Self { mailbox, log, jobs }
    }

    fn start(mailbox: &Mailbox, log: &Arc<WorkStore>) -> Jobs {
        let mut patience = quick().patience;
        patience.command = Duration::from_secs(60);
        patience.silence = Duration::from_secs(60);
        Jobs::new(mailbox.store.clone(), log.clone()).with_patience(patience)
    }

    /// The program ends and starts again.
    pub fn restart(&mut self) {
        self.jobs = Self::start(&self.mailbox, &self.log);
        self.jobs.after_restart().expect("a start");
    }

    pub fn ids(&self, role: FolderRole) -> Vec<MessageId> {
        let account = Some(self.mailbox.account.id.clone());
        let scope = MailScope::Role { account, role };
        let rows = self.mailbox.store.list(&scope, 100_000).expect("a list");
        rows.iter().map(|row| row.id).collect()
    }

    pub fn begin(&self, change: MailChange, ids: &[MessageId]) -> JobId {
        let begun = self.jobs.begin(JobOrigin::You, change, ids, "", None);
        begun.expect("a job")
    }

    /// One look; whether it was interrupted.
    pub async fn run(&self) -> bool {
        let Mailbox {
            account,
            credential,
            ..
        } = &self.mailbox;
        match self.jobs.run(account, credential).await {
            Ok(next) => {
                assert_eq!(next, None);
                false
            }
            Err(error) => {
                eprintln!("interrupted: {error}");
                true
            }
        }
    }

    /// Goes on until nothing is left, over as many connections as it takes.
    pub async fn run_to_the_end(&self) {
        let account = &self.mailbox.account.id;
        for _ in 0..40 {
            self.run_once().await;
            let Some(next) = self.log.next_at(account, Utc::now()).expect("a look") else {
                return;
            };
            tokio::time::sleep((next - Utc::now()).to_std().unwrap_or_default()).await;
        }
        panic!("the jobs do not end");
    }

    pub async fn run_once(&self) {
        let Mailbox {
            account,
            credential,
            ..
        } = &self.mailbox;
        self.jobs.run(account, credential).await.ok();
    }

    /// The line of a step broke after its first command. Before it, the target
    /// would have given this number next.
    pub fn break_off(&self, step: StepId, target_next: u32) {
        let departure = Departure {
            target_next: Some(target_next),
            ..Departure::default()
        };
        self.log.depart(step, &departure).expect("a note");
        let now = Utc::now();
        self.log.postpone(step, now, "lost").expect("a rest");
    }

    pub fn tally(&self, job: JobId) -> JobTally {
        self.log.job(job).expect("a look").expect("a job").tally
    }

    /// Subject, seen, star and UID of the messages of a folder here.
    pub fn rows(&self, role: FolderRole) -> Vec<(String, bool, bool, Option<u32>)> {
        let mut rows: Vec<_> = self
            .mailbox
            .list(role)
            .into_iter()
            .map(|row| {
                (
                    row.subject,
                    row.state.seen,
                    row.state.flagged,
                    row.state.uid,
                )
            })
            .collect();
        rows.sort_unstable();
        rows
    }
}

pub fn done(total: u32, done: u32) -> JobTally {
    JobTally {
        total,
        done,
        ..JobTally::default()
    }
}

/// Every third one is read and every fifth has a star.
pub fn fill(server: &Dovecot, count: usize) {
    for number in 0..count {
        let seen = if number % 3 == 0 { "S" } else { "" };
        let star = if number % 5 == 0 { "F" } else { "" };
        let raw = letter(&format!("m{number}"), &format!("Number {number:04}"));
        server.file(&format!("{number}.a.test"), &format!("{star}{seen}"), &raw);
    }
}

/// The server's own view: subjects and flags of a folder.
pub fn on_server(server: &Dovecot, folder: &str) -> Vec<String> {
    let listed = server.administer(
        &["-f", "tab", "fetch"],
        &["hdr.subject flags", "mailbox", folder, "ALL"],
    );
    let mut listed: Vec<String> = listed
        .lines()
        .skip(1)
        .map(|line| line.replace("\\Recent", "").trim().to_owned())
        .collect();
    listed.sort_unstable();
    listed
}

/// Without a Message-ID.
pub fn nameless(subject: &str) -> String {
    let raw = letter("nameless", subject);
    raw.split_inclusive('\n')
        .filter(|line| !line.to_lowercase().starts_with("message-id"))
        .collect()
}
