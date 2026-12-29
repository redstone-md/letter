//! An address or an account of somebody else that a service names for the first
//! time brings its mail into sight, however friendly the words are.

use letter_attention::{AlertSort, Place, Placement, ReasonValue, Rule, Standing};

use crate::{
    mail::{Mail, hour},
    world::{KNOWN, World, raises, says},
};

const POST: &str = "hello@post.example";

fn world() -> World {
    let world = World::new();
    world.knows(POST, Standing::Proven, KNOWN);
    world
}

fn mail(at: i64, text: &str) -> Mail {
    Mail::new(POST, hour(at), "Good to know", text)
}

fn is_new(placement: &Placement) -> bool {
    raises(placement, Rule::NewAddress)
}

#[test]
fn a_new_address_is_shown_once_and_the_ones_of_the_sender_never() {
    let world = world();
    let own = mail(0, "Write to help@post.example whenever you like.");
    assert_eq!(world.deliver(&own).place, Place::Ordinary);

    let copies = "Copies now go to k.lorenz@elsewhere.example as well.";
    let placement = world.deliver(&mail(1, copies));
    assert_eq!(placement.place, Place::Unclear);
    let words = ReasonValue::Quote("k.lorenz@elsewhere.example".into());
    assert!(says(&placement.reasons, Rule::NewAddress, &words));
    let alert = placement.alert.as_ref().expect("a line in the digest");
    assert_eq!(alert.sort, AlertSort::Digest);

    assert!(!is_new(&world.deliver(&mail(2, copies))));
}

#[test]
fn a_new_bank_account_is_shown_and_a_reference_is_not() {
    let world = world();
    let paid = |account: &str| format!("We pay to {account} from now on.");
    let accounts = [
        ("CZ65 0800 0000 1920 0014 5399", true),
        ("CZ65 0800 0000 1920 0014 5399", false),
        ("DE89370400440532013000", true),
        ("PF71 3254 8819 0277", false),
    ];
    for (at, (account, expected)) in (0..).zip(accounts) {
        let placement = world.deliver(&mail(at, &paid(account)));
        assert_eq!(is_new(&placement), expected, "{account}");
    }
}

/// The form of a web page passes on the address of everybody who writes.
#[test]
fn who_names_others_each_time_says_nothing_new_with_it() {
    let world = world();
    let places = (0..7).map(|at| {
        let text = format!("A message from guest{at}@guests{at}.example arrived.");
        is_new(&world.deliver(&mail(at, &text)))
    });
    let places: Vec<_> = places.collect();
    assert_eq!(places, [true, true, true, true, true, false, false]);
}
