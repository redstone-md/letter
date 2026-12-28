//! Quiet notices of an attack and the watch over its end belong together.

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{CaseState, Place};

use crate::world::{Mailbox, hour, page};

fn start(at: i64) -> (String, DateTime<Utc>) {
    let markup = "<p>Hello Alex,</p><p>we have detected an attack on IP address 192.0.2.14.</p>\
                  <p>No action is needed on your side.</p>";
    page(at, "Attack detected on 192.0.2.14", markup)
}

fn end(at: i64) -> (String, DateTime<Utc>) {
    let markup = "<p>Hello Alex,</p><p>the attack on IP address 192.0.2.14 has ended.</p>";
    page(at, "End of the attack on 192.0.2.14", markup)
}

#[test]
fn a_quiet_attack_without_an_end_comes_forward_after_an_hour() {
    let mailbox = Mailbox::new();
    let days = 1..4;
    let mails: Vec<_> = days
        .flat_map(|day| [start(-24 * day), end(-24 * day + 1)])
        .collect();
    for mail in &mails {
        mailbox.deliver(mail);
    }
    let proposal = mailbox.propose(&mails);
    assert!(
        proposal.texts.iter().all(|text| text.is_ticked),
        "{proposal:#?}"
    );
    mailbox.make_quiet(proposal);

    let attack = start(1);
    assert_eq!(mailbox.deliver(&attack).place, Place::Quiet);
    let after = |minutes| hour(1) + TimeDelta::minutes(minutes);
    assert!(mailbox.watch(after(59)).is_empty());
    let told = mailbox.watch(after(61));
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].state, CaseState::NeedsMe);
    assert_eq!(mailbox.alerts_of(told[0].id), 1);
    assert_eq!(mailbox.deliver(&attack).place, Place::NeedsMe);
    assert!(mailbox.watch(after(62)).is_empty());

    mailbox.deliver(&end(3));
    assert_eq!(mailbox.case(told[0].id).state, CaseState::Done);
}
