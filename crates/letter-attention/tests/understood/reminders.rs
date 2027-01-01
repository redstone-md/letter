//! Three warnings about the same domains are one trouble with one date.

use chrono::{DateTime, Utc};
use letter_attention::{AlertSort, Case, DeadlineBasis};

use crate::{
    TODAY, knows,
    letters::Letter,
    world::{Mailbox, hour},
};

const REGISTRAR: &str = "no-reply@orchard-names.example";
const LIST: &str = "- birch-lane.example\n- fern-hill.example";

fn day(day: i64) -> DateTime<Utc> {
    hour(TODAY + day * 24)
}

fn mail(at: i64, subject: &str, text: &str) -> Letter {
    Letter::new(REGISTRAR, day(at), subject, text)
}

fn stages() -> [Letter; 3] {
    [
        mail(
            0,
            "Your domains expire soon",
            &format!("These domains expire on 1 March 2027:\n\n{LIST}"),
        ),
        mail(
            10,
            "Final notice: your domains are about to expire",
            &format!("These domains expire in 6 days:\n\n{LIST}\n\nThey will be deleted then."),
        ),
        mail(
            20,
            "Your domains have expired",
            &format!("These domains have expired:\n\n{LIST}\n\nRenew them until 20 March 2027."),
        ),
    ]
}

/// The open cases after these mails came in this order, and how many rang.
fn open_after(mails: &[Letter]) -> (Vec<Case>, usize) {
    let mailbox = Mailbox::new(true);
    knows(&mailbox, REGISTRAR);
    let rang = mails.iter().filter(|letter| {
        let alert = mailbox.deliver(letter).alert;
        alert.is_some_and(|alert| alert.sort != AlertSort::Digest)
    });
    let rang = rang.count();
    (mailbox.open_cases(), rang)
}

fn days_left(case: &Case, since: i64) -> Option<i64> {
    let at = case.content.due.as_ref()?.at?;
    Some((at - day(since)).num_days())
}

#[test]
fn each_stage_rings_and_joins_the_case_with_its_date_and_its_title() {
    let [first, second, last] = stages();
    let (cases, rang) = open_after(&[first.clone(), second.clone()]);
    assert_eq!((cases.len(), rang), (1, 2), "{cases:#?}");
    assert_eq!(days_left(&cases[0], 10), Some(5));

    let (cases, rang) = open_after(&[first, second, last]);
    assert_eq!((cases.len(), rang), (1, 3), "{cases:#?}");
    assert_eq!(cases[0].messages.len(), 3);
    assert_eq!(cases[0].content.title, "Your domains have expired");
    assert_eq!(days_left(&cases[0], 20), Some(15));
}

/// The first reading of a mailbox begins with the newest mail.
#[test]
fn the_nearest_date_counts_in_whatever_order_the_mails_are_read() {
    let near = mail(
        0,
        "Your domain",
        "birch-lane.example expires on 20 February 2027.",
    );
    let far = mail(
        2,
        "Your domain",
        "birch-lane.example expires on 20 March 2027.",
    );
    for mails in [[near.clone(), far.clone()], [far, near]] {
        let (cases, _) = open_after(&mails);
        assert_eq!(cases.len(), 1);
        assert_eq!(days_left(&cases[0], 0), Some(6));
    }
}

#[test]
fn notices_about_one_project_are_one_case() {
    let notice = |at, name: &str| {
        let text = format!(
            "Your project {name} has seen no activity and is going to be paused in 3 days."
        );
        mail(
            at,
            &format!("Your project {name} is going to be paused"),
            &text,
        )
    };
    let (cases, _) = open_after(&[notice(0, "birch"), notice(7, "birch"), notice(14, "birch")]);
    assert_eq!(cases.len(), 1, "{cases:#?}");
    assert_eq!(days_left(&cases[0], 14), Some(3));

    let (cases, _) = open_after(&[notice(0, "birch"), notice(1, "fern"), notice(2, "shop-2")]);
    assert_eq!(cases.len(), 3, "{cases:#?}");
}

#[test]
fn reminders_of_one_invoice_are_one_case() {
    let (cases, _) = open_after(&[
        mail(
            0,
            "Your invoice",
            "Invoice no. RE-4711 is due on 20 February 2027. Please pay it.",
        ),
        mail(
            9,
            "Reminder",
            "Invoice RE-4711 is overdue. Please pay it by 1 March 2027.",
        ),
        mail(
            10,
            "Reminder",
            "Invoice RE-4712 is overdue. Please pay it by 1 March 2027.",
        ),
    ]);
    assert_eq!(cases.len(), 2, "{cases:#?}");
}

/// Whoever settles one of them has not settled the other.
#[test]
fn another_thing_trouble_or_sender_has_its_own_case() {
    let first = || {
        mail(
            0,
            "Your domain",
            "birch-lane.example expires on 1 March 2027.",
        )
    };
    let others = [
        mail(
            1,
            "Your domain",
            "fern-hill.example expires on 1 March 2027.",
        ),
        mail(
            1,
            "Your domains",
            "birch-lane.example and fern-hill.example expire on 1 March 2027.",
        ),
        mail(
            1,
            "Your domain",
            "The SSL certificate of birch-lane.example expires on 1 March 2027.",
        ),
        mail(
            1,
            "Your domain",
            "The mail plan for birch-lane.example expires on 1 March 2027.",
        ),
        mail(
            1,
            "Your domain",
            "L'hébergement de birch-lane.example expire le 1 mars 2027.",
        ),
        mail(
            1,
            "Your address",
            "Confirm it, or birch-lane.example will be suspended in 5 days.",
        ),
        mail(
            1,
            "Your domain",
            "We received an abuse report. birch-lane.example expires in 5 days.",
        ),
        mail(
            1,
            "Your domains",
            "All your domains expire on 1 March 2027.",
        ),
        first().unproven(),
    ];
    for (number, mut other) in others.into_iter().enumerate() {
        other.content.message_id = Some(format!("{number}@other.example"));
        let mailbox = Mailbox::new(true);
        knows(&mailbox, REGISTRAR);
        mailbox.deliver(&first());
        mailbox.deliver(&other);
        let case = mailbox.case_of(&first());
        assert_eq!(case.messages.len(), 1, "{number}: {case:#?}");
    }
}

#[test]
fn a_reminder_after_the_case_was_settled_opens_a_new_one() {
    let mailbox = Mailbox::new(true);
    knows(&mailbox, REGISTRAR);
    let [first, second, _] = stages();
    mailbox.deliver(&first);
    mailbox.settle(&first);
    assert!(mailbox.deliver(&second).alert.is_some());
    assert_eq!(mailbox.open_cases().len(), 1);
}

/// The nearer day of a new reminder would not show behind the day that the user
/// chose.
#[test]
fn a_nearer_date_than_the_one_of_the_user_has_its_own_case() {
    for (chosen, cases) in [(30, 2), (2, 1), (-1, 2)] {
        let mailbox = Mailbox::new(true);
        knows(&mailbox, REGISTRAR);
        let [first, second, _] = stages();
        mailbox.deliver(&first);
        {
            let mut cases = mailbox.book.cases.lock().expect("no other thread");
            let due = cases[0].content.due.as_mut().expect("a date");
            (due.at, due.basis) = (Some(day(10 + chosen)), DeadlineBasis::SetByUser);
        }
        mailbox.deliver(&second);
        assert_eq!(mailbox.open_cases().len(), cases, "{chosen}");
    }
}
