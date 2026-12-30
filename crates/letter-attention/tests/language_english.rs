//! Sentence patterns of English mail: what is a loss, what only looks like
//! one, and which day is meant.

mod language_support;

use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use language_support::{corpus::labels, deadlines, local, monday, plain, read};
use letter_attention::What;

const LOSSES: [&str; 7] = [
    "suspended",
    "closed",
    "expires",
    "abuse",
    "legal",
    "overdue",
    "unpaid",
];

/// Everything here was sent on Monday, 28 December 2026.
fn found(text: &str) -> BTreeSet<String> {
    labels(&read(plain("Notice", text)))
}

#[test]
fn a_thing_that_waits_or_broke_is_a_loss() {
    for text in [
        "Your certificate can't be issued until this step is done.",
        "We cannot process your application until we have a copy of your passport.",
        "The nightly backup of web-1 did not complete.",
        "I'll have to refuse the whole network.",
        "We are turning it off in February.",
        "Your flat will stay without heating.",
    ] {
        assert!(
            found(text).contains("suspended"),
            "{text}: {:?}",
            found(text)
        );
    }
    for text in [
        "The slot will be given to another patient.",
        "I'll take the site to someone else.",
        "Your request was declined.",
    ] {
        assert!(found(text).contains("closed"), "{text}: {:?}", found(text));
    }
}

#[test]
fn words_of_a_loss_without_one() {
    for text in [
        "Total paid: 612.36 (card ending 0042).",
        "Outstanding balance: £0.00",
        "The certificates are not due for renewal yet.",
        "All 6 backup jobs finished, 0 failed.",
        "You may have noticed that block storage was slow.",
        "We have received replies from the seller's solicitors.",
        "If the button does not work, copy the link.",
    ] {
        assert!(
            !LOSSES.iter().any(|loss| found(text).contains(*loss)),
            "{text}: {:?}",
            found(text)
        );
    }
}

/// Such an expiry is no loss, and the mail is still worth a look.
#[test]
fn an_expiry_that_renews_itself_stays_notable() {
    let expiry = "Your domain expires next month. ";
    let quiet = read(plain("", &format!("{expiry}Auto-renew is on.")));
    assert!(!labels(&quiet).contains("expires"), "{quiet:?}");
    assert!(quiet.findings.iter().any(|it| it.what == What::Notable));
    for more in [
        "Auto-renew is off.",
        "It will not be renewed automatically.",
        "If auto-renew is on, we renew it.",
        "Auto-renew is on, but your card was declined.",
    ] {
        let text = format!("{expiry}{more}");
        assert!(found(&text).contains("expires"), "{text}");
    }
}

fn days(text: &str) -> Vec<Option<DateTime<Utc>>> {
    let facts = read(plain("Notice", text));
    deadlines(&facts).iter().map(|found| found.at).collect()
}

#[test]
fn the_number_beside_a_weekday_and_the_next_week_count() {
    for (text, day) in [
        ("Please send me the slides by Thursday 7th.", "2027-01-07"),
        (
            "I have to know by Tuesday the 5th at the latest.",
            "2027-01-05",
        ),
        (
            "Please return the form by the end of next week.",
            "2027-01-08",
        ),
        (
            "Please return the form by the end of next month.",
            "2027-01-31",
        ),
    ] {
        let end = local(&format!("{day}T23:59"));
        assert_eq!(days(text), [Some(end)], "{text}");
    }
}

#[test]
fn a_duration_an_event_or_a_far_end_is_no_deadline() {
    for text in [
        "Please update the plugin. I expect them to be back in a day or two.",
        "The flight on Friday 15 January 2027 has been cancelled.",
        "Domain: pinefold.example. Expires: 2028-12-30.",
        "2026-12-28T02:00:01 backup failed.",
    ] {
        assert_eq!(days(text), [], "{text}");
    }
    // A loss may be told in one sentence and its time in the next.
    assert_eq!(
        days("Your server will be suspended. This happens in 24 hours.").len(),
        1
    );
}

/// "Paid by card" was read as "paid by Friday".
#[test]
fn how_a_bill_was_paid_is_no_demand() {
    let demands = |text: &str| {
        let facts = read(plain("Invoice 2041", text));
        let findings = facts.findings.iter();
        findings.filter(|it| it.what == What::Demand).count()
    };
    assert_eq!(demands("Total: 12.00 EUR. Paid by card."), 0);
    assert_eq!(demands("Your order was paid with PayPal."), 0);
    assert_eq!(demands("It must be paid by card within 5 days."), 1);
    assert_eq!(demands("Paid by Friday, please."), 1);
}

const TROUBLE: &str = "Hi Viktor,\n\nour checkout has been failing since this morning, \
    customers see an error 500 when they pay. We are losing orders.";

/// "It" stands before the day on which something ends in Maltese, and such a
/// day was over at its first hour.
#[test]
fn a_request_for_today_has_the_rest_of_the_day() {
    for (text, end) in [
        ("Please send it today.", "2026-12-29T00:00"),
        ("Can you look at it today?", "2026-12-29T00:00"),
    ] {
        let facts = read(plain("Shop", &format!("{TROUBLE}\n\n{text}")));
        let found = deadlines(&facts);
        assert_eq!(found.len(), 1, "{text}: {facts:#?}");
        let left = local(end) - found[0].at.expect("a moment");
        assert!((0..=60).contains(&left.num_seconds()), "{text}: {found:#?}");
    }
    let evening = read(plain(
        "Shop",
        &format!("{TROUBLE}\n\nCan you fix it tonight?"),
    ));
    let at = deadlines(&evening)[0].at.expect("a moment");
    assert!(at > monday() && at < local("2026-12-29T06:00"));
}
