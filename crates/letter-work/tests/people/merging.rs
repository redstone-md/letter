use letter_mail::{People, PersonId};

use crate::support::{Letters, emails};

/// Three people of one address each.
fn three() -> (Letters, [PersonId; 3]) {
    let letters = Letters::new();
    letters.to("Jan Novák <jan@work.example>", 3);
    letters.to("Honza <honza@home.example>", 2);
    letters.to("J. N. <old@past.example>", 1);
    let ids = ["jan@work.example", "honza@home.example", "old@past.example"]
        .map(|email| letters.who(email).id);
    (letters, ids)
}

#[test]
fn a_merged_person_is_found_by_every_name_and_can_be_taken_apart() {
    let (letters, [jan, honza, _]) = three();
    letters.book.merge(jan, honza).expect("merged");
    letters.book.merge(jan, honza).expect("merged again");

    let person = letters.who("honza@home.example");
    assert_eq!((person.id, person.name.as_str()), (jan, "Jan Novák"));
    assert_eq!(emails(&person), ["jan@work.example", "honza@home.example"]);
    assert_eq!(letters.book.person(honza).expect("read"), Some(person));
    assert_eq!(letters.offered("novak").len(), 2);
    assert_eq!(letters.offered("honza"), ["honza@home.example"]);

    letters.book.undo_merge(jan, honza).expect("undone");
    letters.book.undo_merge(jan, honza).expect("undone again");
    assert_eq!(letters.who("honza@home.example").name, "Honza");
    assert_eq!(letters.who("honza@home.example").id, honza);
    assert_eq!(
        emails(&letters.who("jan@work.example")),
        ["jan@work.example"]
    );
    assert_eq!(letters.offered("novak"), ["jan@work.example"]);
}

#[test]
fn merges_are_undone_in_any_order_with_what_happened_since() {
    let (letters, [jan, honza, old]) = three();
    letters.book.rename(honza, "Honza doma").expect("named");
    letters.book.merge(honza, old).expect("merged");
    letters.book.merge(jan, old).expect("merged with both");
    // The name that the user gave wins over the one from mail.
    assert_eq!(letters.who("jan@work.example").name, "Honza doma");
    letters.to("Jan z minulosti <old@past.example>", 9);

    letters.book.undo_merge(honza, old).expect("undone");
    let former = letters.who("old@past.example");
    assert_eq!((former.id, former.name.as_str()), (old, "Jan z minulosti"));
    assert_eq!(letters.who("honza@home.example").id, jan);

    // With the two of the call, although `old` has gone already.
    letters.book.undo_merge(jan, old).expect("undone");
    assert_eq!(letters.who("honza@home.example").id, honza);
    assert_eq!(letters.who("jan@work.example").name, "Jan Novák");
    assert_eq!(letters.who("old@past.example"), former);
}

#[test]
fn only_a_merge_that_joined_somebody_is_undone() {
    let (letters, [jan, honza, old]) = three();
    letters.book.merge(jan, honza).expect("merged");
    letters.book.merge(jan, old).expect("merged");
    let all = letters.who("jan@work.example");
    letters.book.merge(honza, old).expect("one already");
    letters
        .book
        .undo_merge(honza, old)
        .expect("nothing to undo");
    assert_eq!(letters.who("jan@work.example"), all);
}

#[test]
fn letters_written_under_a_common_or_given_name_leave_the_own_one() {
    let (letters, [jan, honza, _]) = three();
    letters.book.merge(jan, honza).expect("merged");
    // The completion put the name of the person there.
    letters.to("Jan Novák <honza@home.example>", 10);
    letters.book.undo_merge(jan, honza).expect("undone");
    assert_eq!(letters.who("honza@home.example").name, "Honza");

    letters.book.rename(jan, "Účetní").expect("named");
    letters.to("Účetní <jan@work.example>", 11);
    letters.book.rename(jan, "").expect("taken back");
    assert_eq!(letters.who("jan@work.example").name, "Jan Novák");

    // What people call themselves outlasts what is read in the user's mail.
    letters.from("Honza N. <honza@home.example>", 5);
    letters.to("Jan Novák <honza@home.example>", 10);
    assert_eq!(letters.who("honza@home.example").name, "Honza N.");
}

#[test]
fn taking_a_name_back_does_not_bring_up_one_from_below() {
    let (letters, [jan, honza, _]) = three();
    letters.book.rename(honza, "Honza @ doma").expect("named");
    letters.book.merge(jan, honza).expect("merged");
    assert_eq!(letters.who("jan@work.example").name, "Honza @ doma");
    letters.book.rename(jan, "").expect("taken back");
    assert_eq!(letters.who("jan@work.example").name, "Jan Novák");
    letters.book.undo_merge(jan, honza).expect("undone");
    assert_eq!(letters.who("honza@home.example").name, "Honza @ doma");
}

#[test]
fn one_address_can_leave_and_the_others_stay_together() {
    let (letters, [jan, honza, old]) = three();
    letters.book.merge(jan, honza).expect("merged");
    letters.book.merge(jan, old).expect("merged");
    letters.book.rename(jan, "Jan").expect("named");

    // The address that holds the others.
    let alone = letters
        .book
        .separate("Jan@work.example")
        .expect("separated");
    assert_ne!(alone, jan);
    let person = letters.who("jan@work.example");
    assert_eq!((person.id, person.name.as_str()), (alone, "Jan Novák"));
    let rest = letters.who("old@past.example");
    assert_eq!((rest.id, rest.name.as_str()), (jan, "Jan"));
    assert_eq!(emails(&rest), ["honza@home.example", "old@past.example"]);
    assert_eq!(letters.offered("jan novak"), ["jan@work.example"]);

    let same = letters
        .book
        .separate("jan@work.example")
        .expect("alone already");
    assert_eq!(same, alone);
    assert_eq!(
        letters
            .book
            .separate("old@past.example")
            .expect("separated"),
        old
    );
    assert!(letters.book.separate("nobody@one.example").is_err());
}

#[test]
fn a_given_name_outlasts_mail_until_it_is_taken_back() {
    let (letters, [jan, ..]) = three();
    letters.book.rename(jan, "  Účetní  ").expect("named");
    letters.from("Jan Novák ml. <jan@work.example>", 30);
    assert_eq!(letters.who("jan@work.example").name, "Účetní");
    assert_eq!(letters.offered("ucet"), ["jan@work.example"]);
    assert_eq!(letters.offered("novak ml"), ["jan@work.example"]);

    letters.book.rename(jan, "").expect("taken back");
    assert_eq!(letters.who("jan@work.example").name, "Jan Novák ml.");
    assert!(letters.offered("ucet").is_empty());
    assert!(letters.book.rename(PersonId(999), "Nobody").is_err());
    assert!(letters.book.person(PersonId(999)).expect("read").is_none());
}
