//! What the user's own servers write. They rarely sign their mail, so nothing
//! but the way it took and its exact words can carry a decision.

use letter_attention::{Act, Place, Placement};
use letter_core::TraceLine;

use crate::{
    letters::Letter,
    world::{Mailbox, hour},
};

const SERVER: &str = "root@vps2.pinefold.example";
const SUBJECT: &str = "Backup on vps2";
const REPORT: &str = "Backup finished.\n\nFiles copied: 48210.\n\nErrors: 0.";

fn report(day: i64, text: &str) -> Letter {
    Letter::new(SERVER, hour(day * 24), SUBJECT, text).unproven()
}

/// Three weeks of the same report, and the user let it pass.
fn after_reports(text: &str) -> Mailbox {
    let mailbox = Mailbox::new(true);
    for day in (0..=21).step_by(3) {
        mailbox.deliver(&report(day, text));
    }
    mailbox.decide_text(&report(21, text), Act::StayVisible);
    mailbox
}

#[track_caller]
fn assert_in_sight(placement: &Placement) {
    let is_in_sight = matches!(placement.place, Place::NeedsMe | Place::Unclear);
    assert!(is_in_sight, "{placement:#?}");
}

#[test]
fn a_report_that_was_let_pass_leaves_from_every_server_of_the_domain() {
    let mailbox = after_reports(REPORT);
    let next = report(22, &REPORT.replace("48210", "51877"));
    assert_eq!(mailbox.deliver(&next).place, Place::Ordinary);

    let attic = "root@attic.pinefold.example";
    for day in (0..=21).step_by(3) {
        let mail = Letter::new(attic, hour(day * 24 + 1), "Backup on attic", REPORT);
        mailbox.deliver(&mail.unproven());
    }
    let mail = Letter::new(attic, hour(23 * 24), "Backup on attic", REPORT).unproven();
    assert_eq!(mailbox.deliver(&mail).place, Place::Ordinary);
}

#[test]
fn a_figure_or_an_account_that_says_something_else_comes_back_into_sight() {
    for (usual, now) in [
        (
            REPORT,
            "Backup finished.\n\nFiles copied: 0.\n\nErrors: 48210.",
        ),
        (
            "Disk of the server: 41 % full.",
            "Disk of the server: 99 % full.",
        ),
        ("Дисков в работе: 4 из 4.", "Дисков в работе: 1 из 4."),
        ("Disků v provozu: 4/4.", "Disků v provozu: 1/4."),
        ("A key was added for deploy1.", "A key was added for root9."),
        (REPORT, "Backup finished.\n\nThe second disk is gone."),
    ] {
        let mailbox = after_reports(usual);
        assert_eq!(mailbox.deliver(&report(22, usual)).place, Place::Ordinary);
        assert_in_sight(&mailbox.deliver(&report(23, now)));
    }
}

#[test]
fn the_decision_does_not_reach_mail_that_came_another_way() {
    let mailbox = after_reports(REPORT);
    let mut foreign = report(22, REPORT);
    for line in &mut foreign.content.trace {
        if let TraceLine::Received(hop) = line {
            hop.address = "203.0.113.66".parse().ok();
        }
    }
    assert_in_sight(&mailbox.deliver(&foreign));

    // An address that signs its mail has no reason to stop.
    let mailbox = Mailbox::new(true);
    for day in (0..=21).step_by(3) {
        mailbox.deliver(&Letter::new(SERVER, hour(day * 24), SUBJECT, REPORT));
    }
    mailbox.decide_text(&report(21, REPORT), Act::StayVisible);
    assert_in_sight(&mailbox.deliver(&report(22, REPORT)));
}

/// "Banned" is a loss by its words. The user knows better, but only for this
/// text and never for a graver loss, a date or his own server.
#[test]
fn a_decided_ban_passes_and_a_graver_loss_does_not() {
    let ban = "The address 198.51.100.81 was banned.";
    let mailbox = after_reports(ban);
    assert_eq!(mailbox.deliver(&report(22, ban)).place, Place::Ordinary);

    for text in [
        "Your account will be terminated.",
        "Your server will be suspended on 3 February 2027.",
    ] {
        let mailbox = after_reports(text);
        assert_in_sight(&mailbox.deliver(&report(22, text)));
    }
}

#[test]
fn only_stay_visible_reaches_unsigned_mail() {
    let mailbox = after_reports(REPORT);
    mailbox.decide_text(&report(22, REPORT), Act::Spam);
    assert_ne!(mailbox.deliver(&report(23, REPORT)).place, Place::Spam);
}
