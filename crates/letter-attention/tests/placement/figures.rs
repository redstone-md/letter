//! A number that is unlike all earlier ones brings a mail into sight.

use letter_attention::{Act, AlertSort, Place, Placement, ReasonValue, Rule, Standing, Target};

use crate::{
    mail::{Mail, hour},
    world::{KNOWN, World, raises, says},
};

const BACKUP: &str = "jobs@store.example";
const DAY: i64 = 24;

fn report(day: i64, size: &str) -> Mail {
    let text = format!(
        "Job office finished.\nStored: {size} GB\n© {} Store",
        2020 + day
    );
    Mail::new(BACKUP, hour(day * DAY), "Nightly job", &text)
}

fn world_after(sizes: &[&str]) -> World {
    let world = World::new();
    world.knows(BACKUP, Standing::Proven, KNOWN);
    for (day, size) in (0..).zip(sizes) {
        world.deliver(&report(day, size));
    }
    world
}

fn is_odd(placement: &Placement) -> bool {
    raises(placement, Rule::OddFigure)
}

const USUAL: [&str; 6] = ["212.4", "212.9", "213.1", "213.6", "214.0", "214.2"];

#[test]
fn a_number_far_from_all_earlier_ones_is_shown_with_its_words() {
    let world = world_after(&USUAL);
    assert_eq!(world.deliver(&report(6, "215.0")).place, Place::Ordinary);

    let placement = world.deliver(&report(7, "0.1"));
    assert_eq!(placement.place, Place::Unclear);
    let alert = placement.alert.as_ref().expect("a line in the digest");
    assert_eq!(alert.sort, AlertSort::Digest, "a guess interrupts nobody");
    let words = ReasonValue::Quote("Stored: 0.1 GB".into());
    assert!(says(&placement.reasons, Rule::OddFigure, &words));
}

#[test]
fn few_values_show_only_the_clearest_exception() {
    let after_two = || world_after(&USUAL[..2]);
    assert!(!is_odd(&after_two().deliver(&report(7, "90.0"))));
    assert!(is_odd(&after_two().deliver(&report(7, "0.0"))));
    let unlike = world_after(&["1.0", "40.0", "3.0"]);
    assert!(!is_odd(&unlike.deliver(&report(7, "900.0"))));
}

/// "Failed logins: 0", twice, and then 214.
#[test]
fn hundreds_after_nothing_are_odd_from_the_second_mail_on() {
    for nothing in 1..=3 {
        let after = world_after(&["0"; 3][..nothing]);
        assert!(is_odd(&after.deliver(&report(7, "214"))));
    }
    for (earlier, now) in [("0", "12"), ("3", "214")] {
        assert!(!is_odd(&world_after(&[earlier]).deliver(&report(7, now))));
    }
}

#[test]
fn values_that_jump_show_nothing() {
    let jumping = ["1.0", "90.0", "12.0", "300.0", "4.0", "55.0"];
    assert!(!is_odd(&world_after(&jumping).deliver(&report(7, "700.0"))));
}

/// 2027 begins for the invented year three days before its first hour.
#[test]
fn a_counter_that_begins_anew_in_january_has_not_fallen() {
    let world = world_after(&[]);
    let new_year = 362;
    for back in (1..7).rev() {
        world.deliver(&report(new_year - back, &(366 - back).to_string()));
    }
    assert!(!is_odd(&world.deliver(&report(new_year, "1"))));

    let steady = world_after(&USUAL);
    assert!(is_odd(&steady.deliver(&report(new_year, "1"))));
}

/// The user looked at mail with the usual numbers, not at this one.
#[test]
fn a_wish_to_see_a_sender_does_not_settle_an_odd_number() {
    let world = world_after(&USUAL);
    let stay = Target::Sender(BACKUP.into());
    world.decide(hour(7 * DAY), Act::StayVisible, stay);
    assert_eq!(world.deliver(&report(8, "0.0")).place, Place::Unclear);
    assert_eq!(world.deliver(&report(9, "214.4")).place, Place::Ordinary);
}

/// Nobody who only uses the name of the sender may teach what is usual.
#[test]
fn unconfirmed_mail_teaches_nothing() {
    let world = World::new();
    world.knows(BACKUP, Standing::NotConfirmed, KNOWN);
    for (day, size) in (0..).zip(USUAL) {
        world.deliver(&report(day, size));
    }
    world.knows(BACKUP, Standing::Proven, KNOWN);
    assert!(!is_odd(&world.deliver(&report(7, "0.1"))));
}
