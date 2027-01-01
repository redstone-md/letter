//! Whole mails in ordinary words, with the real word rules and the real sender
//! check. All mail is invented.
//!
//! No list knows every wording. What these tests protect is the direction of
//! the mistake: a mail that is not understood stays in sight, and news about
//! the world rings nobody.

#[path = "understood/bulk.rs"]
mod bulk;
#[path = "understood/endings.rs"]
mod endings;
#[path = "understood/firsts.rs"]
mod firsts;
#[path = "memory/history.rs"]
mod history;
#[path = "memory/ledger.rs"]
mod ledger;
#[allow(dead_code, reason = "shared with another test program")]
#[path = "buried_ticket/letters.rs"]
mod letters;
#[path = "understood/newsletters.rs"]
mod newsletters;
#[path = "understood/notices.rs"]
mod notices;
#[path = "understood/people.rs"]
mod people;
#[path = "understood/plain_words.rs"]
mod plain_words;
#[path = "understood/providers.rs"]
mod providers;
#[path = "understood/reminders.rs"]
mod reminders;
#[path = "understood/repeated.rs"]
mod repeated;
#[path = "understood/reviews.rs"]
mod reviews;
#[path = "understood/routine.rs"]
mod routine;
#[path = "understood/waiting.rs"]
mod waiting;
#[allow(dead_code, reason = "shared with another test program")]
#[path = "buried_ticket/world.rs"]
mod world;

use letter_attention::{AlertSort, Place, Placement};

use crate::{
    letters::Letter,
    world::{Mailbox, hour},
};

/// The day most of these mails arrive: 13 February 2027 at nine.
const TODAY: i64 = 40 * 24;

fn at_once_or_soon(placement: &Placement) -> bool {
    let alert = placement.alert.as_ref();
    alert.is_some_and(|alert| alert.sort != AlertSort::Digest)
}

/// In front of the user, with or without an alert.
#[track_caller]
fn assert_in_sight(placement: &Placement, about: &str) {
    let is_in_sight = matches!(placement.place, Place::NeedsMe | Place::Unclear);
    assert!(is_in_sight, "{about}: {placement:#?}");
}

#[track_caller]
fn assert_silent(placement: &Placement, about: &str) {
    assert_ne!(placement.place, Place::NeedsMe, "{about}: {placement:#?}");
    assert!(!at_once_or_soon(placement), "{about}: {placement:#?}");
}

/// Three proven mails in forty days make an organisation a known one.
fn knows(mailbox: &Mailbox, from: &str) {
    for day in [0, 20, 39] {
        let text = "Good day, this is only to say that everything is fine.";
        mailbox.deliver(&Letter::new(from, hour(day * 24), "News", text));
    }
}

fn newsletter(from: &str, at: i64, subject: &str, text: &str) -> Letter {
    let mut letter = Letter::new(from, hour(at), subject, text);
    let domain = from.rsplit('@').next().expect("a domain");
    letter.content.bulk.list_id = Some(format!("news.{domain}"));
    letter.content.bulk.unsubscribe = Some(format!("<https://{domain}/out>"));
    letter
}
