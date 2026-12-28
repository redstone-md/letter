//! Notices that report a state: a beginning is only quiet with a known end.

use letter_attention::{Act, Example, Facts, Hindrance, Proven, ServiceState, StateNotice, Topic};
use letter_core::{SourceRange, TextPart};

use crate::{
    notices::{Notice, end},
    world::{Mail, Mailbox, assert_quiet, assert_refused},
};

/// What the rules for states will say about an attack.
fn reports(state: ServiceState) -> impl Fn(&mut Facts) {
    move |facts| {
        facts.state = Some(StateNotice {
            topic: Topic::Attack,
            state,
            object: "192.0.2.1".into(),
            source: SourceRange {
                part: TextPart::Subject,
                start: 0,
                end: 6,
            },
        });
    }
}

fn example(mailbox: &Mailbox, mail: &Mail, state: ServiceState) -> Example {
    let mut example = mailbox.example(mail);
    reports(state)(&mut example.facts);
    example
}

#[test]
fn trouble_without_a_known_end_is_never_quiet() {
    let mailbox = Mailbox::new();
    let starts: Vec<_> = (1..4)
        .map(|day| {
            example(
                &mailbox,
                &Notice::default().mail(-24 * day),
                ServiceState::Trouble,
            )
        })
        .collect();
    let alone = mailbox.propose(&starts);
    assert_eq!(alone.texts[0].hindrance, Some(Hindrance::UnknownEnd));
    assert!(!alone.texts[0].is_ticked);

    mailbox.accept(Act::Quiet, alone, None);
    let trouble = reports(ServiceState::Trouble);
    let placement = mailbox.deliver_as(&Notice::default().mail(1), &trouble);
    assert_refused(&placement, Proven::HasItsEnd, "nobody watches");
}

#[test]
fn a_pair_is_quiet_as_long_as_each_mail_reports_its_state() {
    let mailbox = Mailbox::new();
    let mut examples = Vec::new();
    for day in 1..4 {
        let start = Notice::default().mail(-24 * day);
        examples.push(example(&mailbox, &start, ServiceState::Trouble));
        examples.push(example(&mailbox, &end(-24 * day + 1), ServiceState::Normal));
    }
    let pair = mailbox.propose(&examples);
    assert_eq!(pair.texts.len(), 2);
    assert!(pair.texts.iter().all(|text| text.is_ticked), "{pair:#?}");
    mailbox.accept(Act::Quiet, pair, None);

    let trouble = reports(ServiceState::Trouble);
    let start = mailbox.deliver_as(&Notice::default().mail(1), trouble);
    assert_quiet(&start, "the beginning");
    let over = mailbox.deliver_as(&end(2), reports(ServiceState::Normal));
    assert_quiet(&over, "the end");
    // Two things in one mail, or a word nobody knows: then no state is found.
    let unclear = mailbox.deliver(&Notice::default().mail(3));
    assert_refused(&unclear, Proven::HasItsEnd, "no single state");
}

/// "The check of web-1: passed" and "... failed" have the same subject.
#[test]
fn different_outcomes_are_different_texts() {
    let mailbox = Mailbox::new();
    let check = |at, outcome: &str| {
        let text = format!(
            "Hello Alex,\n\nlast night we have checked the machine again.\n\n\
             The result is: {outcome}.\n\nYou can change the time of the check in the panel.\n\n\
             Host Nord, the team for monitoring"
        );
        mailbox.example(&Mail::plain(at, "Nightly check of web-1", &text))
    };
    let examples: Vec<_> = (1..11)
        .map(|day| check(-24 * day, ["passed", "failed"][usize::from(day % 3 == 0)]))
        .collect();

    let proposal = mailbox.propose(&examples);

    assert_eq!(proposal.texts.len(), 2, "{proposal:#?}");
    let result = |place: usize| {
        let sentences = &proposal.texts[place].sentences;
        let result = sentences
            .iter()
            .find(|it| it.words.starts_with("The result"));
        let result = result.expect("the result is shown");
        (result.words.clone(), result.is_required)
    };
    assert_eq!(result(0), ("The result is: passed.".into(), true));
    assert_eq!(result(1), ("The result is: failed.".into(), true));
}
