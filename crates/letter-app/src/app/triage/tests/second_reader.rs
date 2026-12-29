//! The small reader is asked wherever Letter judges mail, and its guesses keep
//! to their limit. No word list has the words of these mails.

use letter_attention::{Alert, AlertCause, AlertSort, Reason, ReasonValue, Rule, read_records};

use super::*;

const MIRA: &str = "Mira <mira@people.example>";
/// So clear to the reader that each of them would ring alone.
const NEWS: [&str; 4] = [
    "Grandmother fell on the stairs and is in hospital.",
    "Grandfather fell from the ladder and an ambulance took him to hospital.",
    "Grandmother fell in the bathroom and an ambulance took her to hospital.",
    "Grandmother fell on the stairs and an ambulance took her to hospital.",
];

/// The user has written to Mira, and she writes this now.
fn told(bench: &Bench, desk: &Desk) -> Vec<MessageId> {
    bench.receive(MIRA, "Hello", "The tent is dry again.", TimeDelta::days(9));
    bench.write_to("mira@people.example", TimeDelta::days(8));
    desk.catch_up().expect("caught up");
    let mails = NEWS.iter().zip(1..);
    let mails = mails.map(|(text, minutes)| {
        let id = bench.receive(MIRA, "Home", text, TimeDelta::minutes(30 - minutes));
        desk.catch_up().expect("caught up");
        id
    });
    mails.collect()
}

fn is_guess(reason: &Reason) -> bool {
    reason.rule == Rule::SecondOpinion
}

#[test]
fn the_program_asks_the_small_reader() {
    let bench = Bench::new();
    let desk = bench.start();
    for (id, text) in told(&bench, &desk).into_iter().zip(NEWS) {
        assert_eq!(bench.place(id), Place::Unclear, "{text}");
        let mut facts = bench.store.facts_of(&[id]).expect("read");
        let reasons = read_records(&facts.remove(&id).expect("facts")).reasons;
        let guess = reasons.iter().find(|reason| is_guess(reason));
        let words = guess.map(|reason| &reason.value);
        assert_eq!(words, Some(&ReasonValue::Quote(text.into())));
    }
}

#[test]
fn the_preview_of_quiet_mail_asks_it_too() {
    let bench = Bench::new();
    let desk = bench.start();
    let triage = desk.rehearser.triage(bench.work.clone());
    for id in told(&bench, &desk) {
        let pending = bench.store.pending(id).expect("read");
        let evidence = desk.evidence.of(&pending).expect("evidence");
        let facts = triage.read(&evidence).expect("facts");
        let placement = triage.place(&evidence, &facts);
        let placement = placement.expect("placed");
        assert_eq!(placement.place, bench.place(id));
        assert!(placement.reasons.iter().any(is_guess), "{placement:#?}");
    }
}

/// Two guesses a day may ring; the others wait for the digest.
#[test]
fn a_guess_rings_twice_a_day() {
    let bench = Bench::new();
    let desk = bench.start();
    told(&bench, &desk);
    let due = AlertBook::due(bench.work.as_ref()).expect("alerts");
    let guesses = due
        .iter()
        .filter(|alert| alert.request.cause == AlertCause::Guess);
    let mut guesses: Vec<&Alert> = guesses.collect();
    guesses.sort_by_key(|alert| alert.id);
    let sorts: Vec<_> = guesses.iter().map(|alert| alert.request.sort).collect();
    use AlertSort::{Collected, Digest};
    assert_eq!(sorts, [Collected, Collected, Digest, Digest]);
}
