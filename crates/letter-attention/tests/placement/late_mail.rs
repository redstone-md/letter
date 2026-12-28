//! Mail that arrives late, is read late, or carries an absurd date (5.7).

use std::time::{Duration, Instant};

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{CaseState, FoundIn, Place, Relation, Standing, Triage};

use crate::{
    mail::{HOST, Mail, hour},
    world::{FRIEND, KNOWN, World},
};

const SHOP: &str = "desk@shop.example";
const MIRA: &str = "mira@freemail.example";

/// Every mail is a few seconds on its way, so "immediately" is always over when
/// it arrives.
#[test]
fn a_deadline_that_passed_on_the_way_still_counts() {
    for (span, delay) in [
        ("immediately", TimeDelta::seconds(4)),
        ("within 24 hours", TimeDelta::hours(30)),
    ] {
        let world = World::new();
        world.knows(SHOP, Standing::Proven, KNOWN);
        let text = format!("Please send us a statement {span}.");
        let mut mail = Mail::new(SHOP, hour(100), "Form", &text);
        mail.content.written_at = Some(hour(100) - delay);

        assert_eq!(world.deliver(&mail).place, Place::NeedsMe, "{span}");
        assert!(world.case_of(&mail).content.due.is_some());
    }
}

/// The first start reads the newest mail first.
#[test]
fn an_older_threat_gives_its_date_to_the_case_and_is_announced() {
    let world = World::new();
    let reminder = Mail::new(HOST, hour(10), "Complaint NN-417", "It will be locked.");
    world.deliver(&reminder);
    assert!(world.case_of(&reminder).content.due.is_none());

    let text = "Please send us a statement within 24 hours.";
    let placement = world.deliver(&Mail::new(HOST, hour(9), "Complaint NN-417", text));

    let due = world.case_of(&reminder).content.due;
    assert_eq!(due.and_then(|due| due.at), Some(hour(33)));
    assert!(placement.alert.is_some());
}

#[test]
fn a_date_of_an_unconfirmed_mail_never_starts_to_count_down() {
    let world = World::new();
    world.knows(MIRA, Standing::Proven, FRIEND);
    let question = Mail::new(MIRA, hour(0), "Friday", "Does Friday suit you?");
    world.deliver(&question);
    world.knows(MIRA, Standing::NotConfirmed, FRIEND);
    let forged = Mail::new(MIRA, hour(1), "Re: Friday", "Pay within 24 hours.");
    world.deliver(&forged.in_thread_of(&question));
    world.knows(MIRA, Standing::Proven, FRIEND);

    world.deliver(&question);

    let case = world.case_of(&question);
    assert_eq!(case.state, CaseState::NeedsMe);
    assert!(case.content.due.is_some() && !case.content.has_countdown);
}

#[test]
fn dates_at_the_ends_of_time_do_not_panic() {
    let world = World::new();
    let triage = Triage::new(
        world.words.clone(),
        world.senders.clone(),
        world.history.clone(),
        world.book.clone(),
    );
    let mail = Mail::new(HOST, hour(0), "Notice", "It was restarted.");
    let facts = world.facts(&mail);
    for date in [DateTime::<Utc>::MAX_UTC, DateTime::<Utc>::MIN_UTC] {
        let mut evidence = mail.evidence();
        evidence.arrival.at = None;
        evidence.content.written_at = Some(date);
        let placement = triage.place(&evidence, &facts).expect("a place");
        assert_eq!(placement.place, Place::Unclear);
    }
}

/// The time grew with the square of the longest word: minutes for this text.
#[test]
fn a_text_without_spaces_does_not_stop_the_analysis() {
    let world = World::new();
    let text = "a%b.".repeat(125_000);
    let start = Instant::now();
    world.facts(&Mail::new(HOST, hour(0), "x", &text));
    assert!(start.elapsed() < Duration::from_secs(20));
}

#[test]
fn offers_of_servers_in_the_spam_folder_stay_there() {
    let world = World::new();
    let from = "info@cheap.example";
    world.knows(from, Standing::NotConfirmed, Relation::New);
    let mut offer = Mail::new(from, hour(0), "VPS", "Cheap VPS and SSL for everybody.");
    offer.found_in = FoundIn::Spam;
    assert_eq!(world.deliver(&offer).place, Place::Spam);
}
