//! How far each mailbox was read, and how its server checks senders.

use chrono::{DateTime, Utc};
use letter_accounts::{Account, ResultServerSurvey};
use letter_attention::Place;
use letter_mail::{FolderRole, MailScope};

use super::super::engine::Engine;
use crate::{app::triage::Fault, session::Mailbox};

/// Messages of the inbox that are asked for the names of their servers.
const ASKED: usize = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reach {
    /// The inbox never answered, or nothing of it came. Its mail is missing
    /// from the whole report.
    NotRead,
    /// Something is still missing.
    Part,
    /// All but mails that the server cannot hand over or that are empty.
    ButDamaged,
    Whole,
}

pub struct MailboxFinding {
    pub account: Account,
    pub reach: Reach,
    /// Its state with the reasons; `None` before anything was asked.
    pub mailbox: Option<Mailbox>,
    pub local: u64,
    pub remote: u64,
    pub without_text: u64,
    pub oldest: Option<DateTime<Utc>>,
    pub needs_me: u64,
    pub unclear: u64,
    pub names: ServerNames,
}

/// Names under which servers wrote results of sender checks.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ServerNames {
    /// Letter trusts these; empty until it has seen enough mail.
    pub learnt: Vec<String>,
    pub writes_none: bool,
    pub asked: u32,
    /// With the number of messages that carry them.
    pub seen: Vec<(String, u32)>,
}

impl MailboxFinding {
    /// Whether everything is here that can be read at all.
    pub fn is_whole(&self) -> bool {
        self.reach >= Reach::ButDamaged
    }

    /// Mails that nobody can read. Reading asked for each of them.
    pub fn damaged(&self) -> u64 {
        match self.reach {
            Reach::ButDamaged => self.remote.saturating_sub(self.local),
            _ => 0,
        }
    }
}

pub(super) fn read(engine: &Engine, mailboxes: &[Account]) -> Result<Vec<MailboxFinding>, Fault> {
    let learnt = engine.accounts.list()?;
    let mut findings = Vec::with_capacity(mailboxes.len());
    for account in mailboxes {
        let known = learnt.iter().find(|known| known.id == account.id);
        findings.push(find(engine, known.unwrap_or(account))?);
    }
    findings.sort_by_key(|finding| finding.reach);
    Ok(findings)
}

fn find(engine: &Engine, account: &Account) -> Result<MailboxFinding, Fault> {
    let (mut local, mut remote, mut without_text, mut oldest) = (0, 0, 0, None);
    let mut is_compared = true;
    for folder in engine.store.coverage(&account.id)? {
        local += folder.local.min(folder.remote.total);
        remote += folder.remote.total;
        without_text += folder.without_text.min(folder.remote.total);
        // Set once every mail of the folder was read or given up.
        is_compared &= folder.remote.compared_at.is_some();
        oldest = [oldest, folder.oldest].into_iter().flatten().min();
    }
    let places = engine.store.place_counts(Some(&account.id))?;
    let count = |place| {
        let mut counts = places.iter();
        let count = counts.find(|count| count.place == place);
        count.map_or(0, |count| count.total)
    };
    let mailbox = engine.watch.mailbox(&account.id);
    let reach = match &mailbox {
        Some(mailbox) if mailbox.last_read().is_some() && (local > 0 || remote == 0) => {
            let is_over = mailbox.progress.is_some_and(|progress| progress.is_over);
            let mut folders = mailbox.folders.iter();
            let is_through = is_over
                && folders.all(|folder| folder.failure.is_none())
                && mailbox.paused_until.is_none();
            match local == remote {
                true if is_through => Reach::Whole,
                false if is_through && is_compared => Reach::ButDamaged,
                _ => Reach::Part,
            }
        }
        _ => Reach::NotRead,
    };
    Ok(MailboxFinding {
        reach,
        local,
        remote,
        without_text,
        oldest,
        needs_me: count(Place::NeedsMe),
        unclear: count(Place::Unclear),
        names: names(engine, account)?,
        account: account.clone(),
        mailbox,
    })
}

fn names(engine: &Engine, account: &Account) -> Result<ServerNames, Fault> {
    let scope = MailScope::Role {
        account: Some(account.id.clone()),
        role: FolderRole::Inbox,
    };
    let mut survey = ResultServerSurvey::default();
    for row in engine.store.list(&scope, ASKED)? {
        if !row.outgoing {
            survey.observe(&engine.store.content(row.id)?.trace);
        }
    }
    let (asked, seen) = survey.seen();
    Ok(ServerNames {
        learnt: account.result_servers.clone(),
        writes_none: account.writes_no_results,
        asked,
        seen,
    })
}
