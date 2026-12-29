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

const SHOP: &str = "payouts@terminal.example";

fn world_after_lines(lines: &[&str]) -> World {
    let world = World::new();
    world.knows(SHOP, Standing::Proven, KNOWN);
    for (day, line) in (0..).zip(lines) {
        world.deliver(&payout(day, line));
    }
    world
}

fn payout(day: i64, line: &str) -> Mail {
    let text = format!("Your payout is on its way.\n{line}\nThe archive has the rest.");
    Mail::new(SHOP, hour(day * DAY), "Payout", &text)
}

/// Where the next mail with this line goes after others of the same frame.
fn next(earlier: &[&str], line: &str) -> Placement {
    world_after_lines(earlier).deliver(&payout(earlier.len() as i64, line))
}

/// Whoever gets the money now is another one, however near the numbers are.
#[test]
fn another_account_is_shown_whatever_its_size() {
    for (usual, others) in [
        (
            "Paid to: account ending 5520",
            ["0913", "4913", "5521", "9013"],
        ),
        (
            "Pripísané na účet: SK•• 5520",
            ["0193", "4913", "5521", "913"],
        ),
        (
            "Auszahlung: Konto mit der Endung 5520",
            ["0913", "4913", "5521", "7746"],
        ),
        (
            "Banii ajung în contul cu ultimele cifre 5520",
            ["0913", "4913", "5521", "7746"],
        ),
        (
            "Isplata: kartica ****5520",
            ["0913", "4913", "5521", "7746"],
        ),
        (
            "Payout to account no. 5520",
            ["0913", "4913", "5521", "7746"],
        ),
    ] {
        for earlier in [1, 8] {
            let earlier = vec![usual; earlier];
            assert!(!is_odd(&next(&earlier, usual)), "{usual}");
            for other in others {
                let line = usual.replace("5520", other);
                let placement = next(&earlier, &line);
                assert!(is_odd(&placement), "{line} after {}", earlier.len());
                assert_eq!(placement.place, Place::Unclear);
            }
        }
    }
}

/// The new account may have other words than the old one.
#[test]
fn another_account_is_shown_beside_other_words_too() {
    let usual = ["Paid to: account ending 5520"; 3];
    assert!(is_odd(&next(&usual, "Paid to: card ****0913")));
    assert!(!is_odd(&next(&usual, "Paid to: card ****5520")));
}

/// A decision about the sender was made for the account that he named then.
#[test]
fn a_wish_to_see_a_sender_does_not_settle_another_account() {
    let world = world_after_lines(&["Paid to: account ending 5520"; 6]);
    world.decide(hour(6 * DAY), Act::StayVisible, Target::Sender(SHOP.into()));
    let same = world.deliver(&payout(7, "Paid to: account ending 5520"));
    assert_eq!(same.place, Place::Ordinary);
    let other = world.deliver(&payout(8, "Paid to: account ending 4913"));
    assert_eq!(other.place, Place::Unclear);
}

#[test]
fn a_number_that_is_another_one_each_time_is_no_account() {
    for line in [
        "Invoice 5520",
        "Invoice no. 0913",
        "Order ending 5520",
        "Parcel number ending in 5520",
        "Ticket #5520",
        "Rechnung Nr. 5520",
        "Zásilka končící 5520",
        "Заказ № 5520",
        "Счёт № 5520",
        "Račun br. 5520",
        "Colis se terminant par 5520",
    ] {
        let numbers = ["5520", "5533", "5547", "5561", "5570", "5588"];
        let lines = numbers.map(|number| line.replace("5520", number).replace("0913", number));
        let lines = lines.each_ref().map(String::as_str);
        for other in ["5593", "0913", "4913"] {
            let other = line.replace("5520", other).replace("0913", other);
            assert!(!is_odd(&next(&lines, &other)), "{other}");
        }
    }
}

/// A terminal names the card of every customer.
#[test]
fn who_names_another_card_each_time_shows_nothing() {
    let cards = ["4417", "0913", "8812", "2207", "7731", "3305"];
    let lines = cards.map(|card| format!("Paid with card ending {card}"));
    let lines = lines.each_ref().map(String::as_str);
    assert!(!is_odd(&next(&lines, "Paid with card ending 6102")));
}

/// "Счёт" is an account and an invoice, and a number after a name may be
/// anything. Only an account stays the same.
#[test]
fn a_doubtful_number_is_an_account_where_it_never_changed() {
    for (line, other) in [
        ("Перевод на счёт № 4417", "Перевод на счёт № 4418"),
        ("Account: Lipa, 4417", "Account: Lipa, 0913"),
    ] {
        assert!(is_odd(&next(&[line; 6], other)), "{other}");
        assert!(!is_odd(&next(&[line; 2], other)), "{other}");
    }
}
