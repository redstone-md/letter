use std::fs;

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::History;
use letter_core::{Address, TomlFile};
use letter_mail::{Draft, DraftStore, JobId, JobLog, JobOrigin, MailChange, NewJob, OutboxLog};
use letter_settings::{MailMode, Settings};
use letter_spam::{SpamClassifier, SpamEvidence, SpamModel, Verdict};
use letter_work::{Access, AddedWork, OrganisationAccess};

use crate::{
    computer::{ALL, Computer, TRUSTED, now},
    lived_in::lived_in,
    mail::{hour, key, print, seen},
    together::{outgoing, step},
};

/// Tables that have to be the same afterwards, numbers included.
const SAME: &[&str] = &[
    "cases",
    "case_messages",
    "case_objects",
    "decisions",
    "decision_texts",
    "approvals",
    "organisations",
    "organisation_domains",
    "objects",
    "observations",
    "mail_counts",
    "texts",
    "observed_texts",
    "read_back",
    "returns",
    "alerts",
    "alert_messages",
    "kept",
    "people",
    "person_addresses",
    "address_uses",
    "unsubscribed",
];

#[test]
fn another_computer_gets_the_same_state() {
    let there = lived_in();
    let mut settings = Settings {
        mode: MailMode::Messenger,
        mcp_server: true,
        ..Settings::default()
    };
    settings.pictures.trust("news@example.net");
    let theme = include_str!("../../../letter-settings/themes/airmail.toml");
    let themes = there.paths.themes_dir();
    fs::create_dir_all(&themes).expect("a folder");
    fs::write(themes.join("mine.toml"), theme).expect("a theme");
    let mut spam = SpamClassifier::new(SpamModel::default());
    let advert = SpamEvidence {
        name: "Winning Offers",
        sender: "win@example.net",
        subject: "You won",
        body: "Click here",
        flagged_by_server: false,
    };
    spam.learn(&advert, Verdict::Spam);
    let model = TomlFile::<SpamModel>::new(there.paths.spam_model());
    model.save(spam.model()).expect("a filter");
    there.export(&settings);

    let here = Computer::new();
    let preview = here.preview(&there);
    assert!(here.rows("cases").is_empty(), "a preview changes nothing");
    let host = OrganisationAccess {
        id: "host.example".into(),
        name: "host.example".into(),
        joined_domains: vec!["host.example.org".into()],
        ..OrganisationAccess::default()
    };
    let expected = [
        Access::Server,
        Access::PicturesOf("news@example.net".into()),
        Access::Organisation(host),
    ];
    assert_eq!(preview.access, expected);
    assert_eq!(
        preview.new_accounts,
        there.accounts.list().expect("accounts")
    );
    assert_eq!(preview.new_themes, ["mine"]);
    assert!(preview.brings_spam_filter && preview.changes_settings);
    assert_eq!(preview.new_replies, ["Offer"]);
    assert_eq!(preview.lost_files, ["price list.pdf"]);
    let imported = here.import(&there, TRUSTED);

    assert_eq!(imported.work, preview.work);
    assert_eq!((imported.work.cases, imported.work.decisions), (2, 2));
    assert_eq!(imported.work.approvals, 1);
    assert_eq!((imported.work.newsletters, imported.work.views), (1, 2));
    let names = |computer: &Computer| {
        let views = computer.work.views().expect("views").into_iter();
        views
            .map(|view| (view.name, view.query))
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&here)[0].0, "Talks");
    assert_eq!(names(&here), names(&there));
    for table in SAME {
        assert_eq!(here.rows(table), there.rows(table), "{table}");
    }
    let job = here.work.job(JobId(1)).expect("read").expect("a job");
    assert_eq!(job.reason, "decided 1");
    assert_eq!(here.settings(), settings);
    assert_eq!(here.accounts.list().ok(), there.accounts.list().ok());
    assert!(here.paths.themes_dir().join("mine.toml").exists());
    let learned = TomlFile::<SpamModel>::new(here.paths.spam_model()).load();
    assert_eq!(learned.expect("a filter"), *spam.model());

    let replies = here.replies.list().expect("replies").0;
    assert_eq!(replies[0].text, "Dear {name}");
    assert!(replies[0].files.is_empty(), "a path from elsewhere");

    let again = here.preview(&there);
    assert!(again.access.is_empty());
    assert!(again.new_replies.is_empty() && again.kept_replies.is_empty());
    let again = here.import(&there, TRUSTED);
    assert_eq!(again.work, AddedWork::default(), "nothing is added twice");
    assert_eq!(again.settings, None);
    for table in SAME {
        assert_eq!(here.rows(table), there.rows(table), "{table}");
    }
}

#[test]
fn mail_with_strange_dates_does_not_spoil_a_file() {
    let there = Computer::new();
    let dates = [
        DateTime::<Utc>::MAX_UTC,
        hour(0) - TimeDelta::days(60 * 365),
    ];
    for (number, at) in (1..).zip(dates) {
        let mut mail = seen(number, at);
        mail.prints = vec![print("backup")];
        there.work.record(&mail).expect("seen");
        mail.key = key(number + 10);
        mail.written_to = vec!["ann@example.net".into()];
        there.work.record(&mail).expect("seen");
    }
    there.export(&Settings::default());

    let here = Computer::new();
    assert_eq!(here.import(&there, ALL).work.mails, 4);
    assert_eq!(here.rows("observed_texts"), there.rows("observed_texts"));
    assert_eq!(here.rows("written"), there.rows("written"));
}

#[test]
fn queued_mail_arrives_as_drafts_and_nothing_can_go_out() {
    let there = Computer::new();
    let account = key(1).account().clone();
    let draft = Draft {
        subject: "Offer".into(),
        body: "Dear Ann".into(),
        to: vec![Address::new("Ann", "ann@example.net")],
        ..Draft::default()
    };
    let id = there
        .work
        .create(hour(1), &account, None, &draft)
        .expect("a draft");
    let mut held = outgoing("held@example.com", hour(9));
    held.draft = Some(id);
    OutboxLog::add(&there.work, hour(1), &held).expect("queued");
    // Its draft is gone, and its source hides who got a blind copy.
    let alone = outgoing("alone@example.com", hour(2));
    OutboxLog::add(&there.work, hour(2), &alone).expect("queued");
    let taken = OutboxLog::take(&there.work, hour(2)).expect("a look");
    assert!(taken.is_some(), "it is on its way");
    there.export(&Settings::default());

    let here = Computer::new();
    let imported = here.import(&there, ALL).work;

    let queued: Vec<_> = imported
        .queued
        .iter()
        .map(|letter| (letter.subject.as_str(), letter.may_be_out))
        .collect();
    assert_eq!(queued, [("Offer", false), ("Hello", true)]);
    assert!(here.rows("outbox").is_empty());
    assert_eq!(OutboxLog::next_at(&here.work).expect("a look"), None);
    let drafts = here.work.drafts().expect("drafts");
    assert_eq!(drafts.len(), 2);
    let alone = drafts
        .iter()
        .find(|draft| draft.subject == "Hello")
        .expect("a draft");
    let alone = here
        .work
        .draft(alone.id)
        .expect("read")
        .expect("a draft")
        .content;
    assert_eq!(alone.body, "How are you?");
    assert_eq!(alone.bcc, [Address::new("", "hidden@example.net")]);
    assert_eq!(alone.from, Some(Address::new("", "ops@example.com")));
    assert!(here.import(&there, ALL).work.queued.is_empty());
}

#[test]
fn unfinished_work_on_the_servers_is_not_taken_over() {
    let there = Computer::new();
    let job = NewJob {
        origin: JobOrigin::You,
        change: MailChange::Seen(true),
        reason: String::new(),
        undo_of: None,
        is_urgent: false,
        hold_until: None,
        steps: vec![step()],
    };
    let id = JobLog::add(&there.work, hour(1), &job).expect("a job");
    there.work.start(id).expect("started");
    there.export(&Settings::default());

    let here = Computer::new();
    here.import(&there, ALL);

    assert_eq!(here.rows("jobs").len(), 1);
    assert!(here.work.unfinished().expect("read").is_empty());
    let account = key(1).account().clone();
    assert!(
        JobLog::take(&here.work, &account, now())
            .expect("a look")
            .is_none()
    );
}

#[test]
fn the_file_holds_no_secret_and_only_its_owner_reads_it() {
    let there = lived_in();
    let size = there.export(&Settings::default()).size;
    let file = fs::File::open(there.file()).expect("the file");
    let mut archive = zip::ZipArchive::new(&file).expect("an archive");
    let names: Vec<_> = archive
        .file_names()
        .map(|name| name.expect("a name").into_owned())
        .collect();
    let expected = [
        "manifest.json",
        "settings.toml",
        "accounts.toml",
        "replies.toml",
        "work.sqlite3",
    ];
    assert_eq!(names, expected);
    assert_eq!(file.metadata().expect("facts").len(), size);
    let entry = archive.by_name("accounts.toml").expect("accounts");
    let accounts = std::io::read_to_string(entry).expect("text");
    assert!(accounts.contains("ops@example.com") && !accounts.contains("password"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = file.metadata().expect("facts").permissions().mode();
        assert_eq!(mode & 0o077, 0);
    }
}
