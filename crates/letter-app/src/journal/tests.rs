//! The journal over the mail of the demo.

use std::cell::OnceCell;

use chrono::{DateTime, Local, TimeDelta, Utc};
use letter_attention::{Act, DecidedBy, Ledger, NewDecision, ReturnItem, Target};
use letter_core::Place;
use letter_mail::{FolderRole, MailChange, MailScope, MessageId};
use letter_settings::Settings;

use super::{
    entry::{By, Entry, Fate, Inside, Journal, Name, Period, WayBack},
    insides,
    reader::{Extent, JournalReader},
};
use crate::app::{services::Services, triage::Command};

fn read(services: &Services, now: DateTime<Utc>, period: Period) -> Journal {
    let reader = JournalReader {
        store: services.store.clone(),
        work: services.work.clone(),
        folders: Vec::new(),
        now,
        newsletters: OnceCell::default(),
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

/// The server heard of it as well, so both have one line and one way back.
#[test]
fn spam_of_the_user_has_one_line_that_brings_the_mail_back() {
    let services = Services::demo(&Settings::default()).expect("the demo");
    let inbox = MailScope::Role {
        account: None,
        role: FolderRole::Inbox,
    };
    let mail = services.store.list(&inbox, 1).expect("a list").remove(0);
    let stands_in_inbox = || {
        let mails = services.store.list(&inbox, 5).expect("a list");
        mails.iter().any(|it| it.key == mail.key)
    };
    let folder_of = || {
        let id = services.store.ids_of(&mail.key).expect("read")[0];
        services.store.message(id).expect("the mail").folder
    };
    let folder = folder_of();
    let decisions = &services.desk.decisions;
    let item = ReturnItem::Mail(mail.key.clone());
    let receipt = decisions.carry_out(item, Command::Spam);
    let receipt = receipt.expect("carried out");
    let lines = receipt.decisions().to_vec();
    let followed = services
        .dispatch
        .follow(&services.store, &receipt.moves, &lines);
    assert_eq!(followed.expect("written down").jobs.len(), 1);
    assert!(!stands_in_inbox());
    let journal = read(&services, Utc::now(), Period::Today);
    let is_job = |entry: &Entry| matches!(entry.name, Name::Job(_));
    assert!(!journal.entries.iter().any(is_job));
    // The rule for its text is not one more mail.
    let entry = of(&journal, &Name::Decisions(lines[lines.len() - 1]));
    assert_eq!(entry.detail, mail.subject);

    let (last, others) = lines.split_last().expect("decisions");
    for line in others {
        decisions.undo_decision(*line).expect("taken back");
    }
    // The sender still counts as spam.
    let moves = services.dispatch.moves_of(others).expect("read");
    assert!(moves.is_empty() && !others.is_empty());
    decisions.undo_decision(*last).expect("taken back");
    let moves = services.dispatch.moves_of(&[*last]).expect("read");
    services.dispatch.undo(&moves).expect("moved back");
    assert!(stands_in_inbox());
    assert_eq!(folder_of(), folder);
}

#[test]
fn a_deletion_can_be_called_off_until_the_server_did_it() {
    let services = Services::demo(&Settings::default()).expect("the demo");
    let scope = MailScope::Role {
        account: None,
        role: FolderRole::Inbox,
    };
    let mail = services.store.list(&scope, 1).expect("a list").remove(0);
    let written = services
        .dispatch
        .change(MailChange::Delete, &[mail.id], "test");
    let job = written.expect("an act").jobs[0];
    let fate = || {
        let journal = read(&services, Utc::now(), Period::Today);
        of(&journal, &Name::Job(job)).fate.clone()
    };
    services.dispatch.pause(job, true).expect("a stop");
    assert_eq!(fate(), Fate::Open(WayBack::Deletion(job), None));
    assert!(services.dispatch.call_off(&[job]).expect("called off"));
    assert_eq!(fate(), Fate::TakenBack);
}

/// The last word of the user is that the mail comes out of the trash.
#[test]
fn mail_taken_out_of_the_trash_is_not_erased_by_a_deletion_that_waits() {
    let services = Services::demo(&Settings::default()).expect("the demo");
    let in_role = |role| {
        let scope = MailScope::Role {
            account: None,
            role,
        };
        services.store.list(&scope, 100).expect("a list")
    };
    let mut inbox = in_role(FolderRole::Inbox);
    let (mail, other) = (inbox.remove(0), inbox.remove(0));
    let dispatch = &services.dispatch;
    let change = |change, id| {
        let written = dispatch.change(change, &[id], "");
        written.expect("an act").jobs[0]
    };
    let thrown = change(MailChange::Move(FolderRole::Trash), mail.id);
    let mut trash = in_role(FolderRole::Trash).into_iter();
    let copy = trash.find(|it| it.key == mail.key).expect("in the trash");
    let erased = change(MailChange::Delete, copy.id);
    let kept = change(MailChange::Delete, other.id);

    assert!(dispatch.undo(&[thrown]).expect("an undo").brings_back);
    let journal = read(&services, Utc::now(), Period::Today);
    let fate = |job| of(&journal, &Name::Job(job)).fate.clone();
    assert_eq!(fate(erased), Fate::TakenBack);
    assert_eq!(fate(kept), Fate::Open(WayBack::Deletion(kept), None));
}
