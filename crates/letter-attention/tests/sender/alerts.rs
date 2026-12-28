//! The limit for unconfirmed mail, and what the acceptance rows need from the
//! sender check.

use letter_attention::{
    Alert, AlertCause, AlertId, AlertLimit, AlertRequest, AlertSort, AlertState, Party, Relation,
    Standing,
};

use crate::{
    ledger::{Book, organisation},
    world::{World, at_gmail, hour, key},
};

fn request(party: &Party, mark: &str) -> AlertRequest {
    AlertRequest {
        sort: AlertSort::Collected,
        cause: AlertCause::MyObject,
        message: key(mark),
        case: None,
        party: party.clone(),
        mark: mark.into(),
        text: None,
        is_unconfirmed: true,
    }
}

fn shown(request: AlertRequest, hour_of_day: i64) -> Alert {
    Alert {
        id: AlertId(hour_of_day),
        request,
        state: AlertState::Posted,
        count: 1,
        requested_at: hour(100, hour_of_day),
        posted_at: None,
        repeated_at: None,
    }
}

#[test]
fn a_forged_ticket_does_not_use_up_the_alert_of_the_real_one() {
    let world = World::with(Book {
        organisations: vec![organisation(&["host.example"], true)],
        ..Book::default()
    });
    let forged = at_gmail("abuse@host.example", "spf=pass smtp.mailfrom=evil.example");
    let real = at_gmail(
        "abuse@host.example",
        "spf=softfail smtp.mailfrom=host.example",
    );
    let [forged, real] = [forged, real].map(|mail| world.check(&mail));
    for facts in [&forged, &real] {
        assert_eq!(facts.standing, Standing::NotConfirmed);
        assert_eq!(facts.relation, Relation::KnownOrganisation);
    }

    let morning = request(&forged.party, "417 evil.example");
    assert!(AlertLimit::allows(&morning, &[]));
    let afternoon = request(&real.party, "981 host.example");
    let today = [shown(morning, 8)];
    assert!(AlertLimit::allows(&afternoon, &today));
    assert_eq!(AlertLimit::fit(afternoon.clone(), &today), afternoon);
}

/// The date and the alert of the acceptance row follow from these two facts.
#[test]
fn a_stranger_with_a_valid_signature_is_proven_and_new() {
    let mail = at_gmail(
        "abuse@reports.example",
        "dkim=pass header.d=reports.example",
    );
    let facts = World::new().check(&mail);
    assert_eq!(
        (facts.standing, facts.relation),
        (Standing::Proven, Relation::New)
    );
}

#[test]
fn from_the_sixth_on_the_standing_alert_counts() {
    let party = Party::Person("a@host.example".into());
    let mut today: Vec<_> = (1..=5)
        .map(|number| shown(request(&party, &format!("forged {number}")), number))
        .collect();
    let sixth = request(&party, "forged 6");

    assert!(!AlertLimit::allows(&sixth, &today));
    assert_eq!(AlertLimit::fit(sixth.clone(), &today).mark, "forged 5");
    assert!(
        AlertLimit::allows(&request(&party, "forged 1"), &today),
        "known"
    );
    let confirmed = AlertRequest {
        is_unconfirmed: false,
        ..sixth.clone()
    };
    assert!(AlertLimit::allows(&confirmed, &today));
    let other = request(&Party::Person("b@other.example".into()), "forged 6");
    assert!(AlertLimit::allows(&other, &today));

    // Counting on an alert that was opened would tell nobody.
    today[4].state = AlertState::Opened;
    assert_eq!(AlertLimit::fit(sixth.clone(), &today).mark, "forged 4");

    today[0].state = AlertState::Dropped;
    assert!(AlertLimit::allows(&sixth, &today), "one was never shown");
}
