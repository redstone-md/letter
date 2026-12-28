//! The journal over the mail of the demo.

use chrono::{DateTime, Local, TimeDelta, Utc};
use letter_attention::{Act, DecidedBy, Ledger, NewDecision, Target};
use letter_core::Place;
use letter_mail::{FolderRole, MailChange, MailScope, MessageId};
use letter_settings::Settings;

use super::{
    entry::{By, Entry, Fate, Inside, Journal, Name, Period, WayBack},
    insides,
    reader::{Extent, JournalReader},
};
use crate::app::services::Services;

fn read(services: &Services, now: DateTime<Utc>, period: Period) -> Journal {
    let reader = JournalReader {
        store: services.store.clone(),
        work: services.work.clone(),
        folders: Vec::new(),
        now,
    };
    let extent = Extent {
        period,
        today: Local::now().date_naive(),
        account: None,
    };
    reader.read(&extent).expect("a journal")
}

fn of<'a>(journal: &'a Journal, name: &Name) -> &'a Entry {
    let mut entries = journal.entries.iter();
    entries.find(|entry| entry.name == *name).expect("an entry")
}

/// Whatever arrived stands in one of the numbers, and quiet mail under a cause.
#[test]
fn the_sum_adds_up_and_quiet_mail_has_a_cause() {
    let services = Services::demo(&Settings::default()).expect("the demo");
    let quiet = NewDecision {
        by: DecidedBy::You,
        act: Act::Quiet,
        target: Target::every_newsletter(),
    };
    let decide = |at| services.work.decide(at, &quiet).expect("a rule");
    decide(Utc::now() - TimeDelta::minutes(1));
    // Taking the second one back lets everything it reaches be judged again.
    let second = decide(Utc::now());
    let undone = services.desk.decisions.undo_decision(second);
    undone.expect("an undo");
    services.desk.catch_up().expect("a second look");
    let journal = read(&services, Utc::now(), Period::Month);
    let sum = &journal.sum;
    let places: u64 = sum.places.iter().map(|(_, count)| count).sum();
    assert_eq!(sum.received, places);
    let quiet = sum.places.iter().find(|(place, _)| *place == Place::Quiet);
    let entries = journal.entries.iter();
    let caused = entries.filter(|entry| matches!(entry.name, Name::Quiet(_)));
    assert_eq!(
        quiet.map(|(_, count)| *count),
        Some(caused.map(|it| it.mails).sum())
    );
    assert!(quiet.is_some_and(|(_, count)| *count > 20), "{sum:?}");
    // Decisions of the owner stand there with a way back.
    let decided = journal.entries.iter().filter(|entry| entry.by == By::You);
    let (undone, open): (Vec<_>, Vec<_>) = decided.partition(|entry| entry.fate == Fate::TakenBack);
    assert_eq!(undone.len(), 1);
    assert!(
        !open.is_empty()
            && open
                .iter()
                .all(|entry| matches!(entry.fate, Fate::Open(..)))
    );
}

#[test]
fn a_job_is_text_after_thirty_days_and_its_undo_has_a_line_of_its_own() {
    let services = Services::demo(&Settings::default()).expect("the demo");
    let scope = MailScope::Role {
        account: None,
        role: FolderRole::Inbox,
    };
    let mails = services.store.list(&scope, 3).expect("a list");
    let ids: Vec<MessageId> = mails.iter().map(|mail| mail.id).collect();
    let archive = MailChange::Move(FolderRole::Archive);
    let written = services.dispatch.change(archive, &ids, "test");
    let job = written.expect("an act").jobs[0];

    let now = Utc::now();
    let journal = read(&services, now, Period::Today);
    let entry = of(&journal, &Name::Job(job));
    assert_eq!(entry.mails, 3);
    assert!(matches!(&entry.fate, Fate::Open(WayBack::Job(id), _) if *id == job));
    let inside = Inside::Job(job);
    let (rows, hidden) = insides::read(&services.store, &services.work, &inside).expect("rows");
    let mut found: Vec<_> = rows.iter().filter_map(|row| row.mail).collect();
    found.sort_unstable_by(|one, other| other.cmp(one));
    assert_eq!((found, hidden), (ids, 0));

    let later = read(&services, now + TimeDelta::days(31), Period::Today);
    let old = of(&later, &Name::Job(job));
    assert_eq!((&old.fate, &old.inside), (&Fate::Expired, &Inside::Nothing));

    services.dispatch.undo(&[job]).expect("an undo");
    let journal = read(&services, Utc::now(), Period::Today);
    assert_eq!(of(&journal, &Name::Job(job)).fate, Fate::TakenBack);
}
