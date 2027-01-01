//! A build that fails twelve times is one trouble.

use letter_attention::{AlertSort, CaseState};

use crate::{
    TODAY, knows,
    letters::Letter,
    world::{Mailbox, hour},
};

const FORGE: &str = "notifications@forge.example";
const BACKUP: &str = "[mira/shop] Run failed: Nightly backup - main";

/// The sender signs nothing but his address, so each mail needs its own hour.
fn run(at: i64, title: &str, text: &str) -> Letter {
    let commit = format!("{title} ({:x})", 0xabc_1234 + at * 7919);
    let mut letter = Letter::new(FORGE, hour(TODAY + at), &commit, text);
    letter.content.bulk.list_id = Some("shop.mira.forge.example".into());
    letter.content.precedence = Some("list".into());
    letter
}

fn mailbox() -> Mailbox {
    let mailbox = Mailbox::new(true);
    knows(&mailbox, FORGE);
    mailbox
}

const LOG: &str = "Some jobs were not successful.\n\n* build failed in 3 minutes and 12 seconds";

/// Two days and a half: the user hears of it on each of them, and not of each run.
#[test]
fn twelve_failures_of_one_work_are_one_case_and_one_alert_a_day() {
    let mailbox = mailbox();
    let runs: Vec<_> = (0..12)
        .map(|at| mailbox.deliver(&run(at * 5, BACKUP, LOG)))
        .collect();
    let alerts: Vec<_> = runs.into_iter().filter_map(|it| it.alert).collect();

    let cases = mailbox.open_cases();
    assert_eq!(cases.len(), 1, "{cases:#?}");
    assert_eq!(cases[0].messages.len(), 12);
    assert_eq!(cases[0].content.due, None);
    assert_eq!(alerts.len(), 3);
    assert!(alerts.iter().all(|alert| alert.sort == AlertSort::AtOnce));
}

/// "Backup failed" does not say which one, so its text has to.
#[test]
fn a_title_that_names_no_work_is_compared_with_its_text() {
    for (first, second, cases) in [
        (
            "Backup of db-1 failed after 3 minutes.",
            "Backup of db-1 failed after 14 minutes.",
            1,
        ),
        ("Backup of db-1 failed.", "Backup of db-2 failed.", 2),
        ("Backup failed.", "Backup failed, all data is gone.", 2),
        (
            "Backup failed.",
            "Backup failed. Please replace the disk.",
            2,
        ),
    ] {
        let mailbox = mailbox();
        mailbox.deliver(&run(0, "Backup failed", first));
        mailbox.deliver(&run(3, "Backup failed", second));
        assert_eq!(mailbox.open_cases().len(), cases, "{second}");
    }
}

#[test]
fn another_workflow_branch_or_server_has_its_own_case() {
    let mailbox = mailbox();
    for (at, title) in [
        BACKUP,
        "[mira/shop] Run failed: Deploy - main",
        "[mira/shop] Run failed: Nightly backup - dev",
        "Backup failed: db-1",
        "Backup failed: db-2",
    ]
    .into_iter()
    .enumerate()
    {
        mailbox.deliver(&run(at as i64, title, "Backup failed."));
        assert_eq!(mailbox.open_cases().len(), at + 1, "{title}");
    }
}

/// The words of a familiar title must not hide what is new below them.
#[test]
fn a_failure_that_says_more_opens_its_own_case_and_rings() {
    for more in [
        "Your payment was declined, pay by 20 February 2027.",
        "Your account has been suspended because of an abuse report.",
        "Your server will be suspended.",
        "All data will be deleted in 24 hours.",
    ] {
        let mailbox = mailbox();
        mailbox.deliver(&run(0, BACKUP, LOG));
        let placement = mailbox.deliver(&run(3, BACKUP, &format!("Backup failed. {more}")));
        assert_eq!(mailbox.open_cases().len(), 2, "{more}");
        let sort = placement.alert.map(|alert| alert.sort);
        assert_eq!(sort, Some(AlertSort::AtOnce), "{more}");
    }
}

#[test]
fn a_settled_failure_and_an_unproven_copy_join_nothing() {
    let mailbox = mailbox();
    let first = run(0, BACKUP, LOG);
    mailbox.deliver(&first);
    mailbox.deliver(&run(3, BACKUP, LOG).unproven());
    assert_eq!(mailbox.case_of(&first).messages.len(), 1);

    mailbox.settle(&first);
    let placement = mailbox.deliver(&run(6, BACKUP, LOG));
    assert_eq!(mailbox.case_of(&first).state, CaseState::Done);
    assert_eq!(mailbox.open_cases().len(), 1);
    assert!(placement.alert.is_some());
}
