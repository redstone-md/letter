//! What an approval reaches: trials, undo, the later decision, people.

use letter_attention::{Act, GateAnswer, Ledger, Place, Proven, ReasonValue, Rule, Target};

use crate::{
    notices::{Notice, end},
    world::{Mail, Mailbox, assert_quiet, assert_refused, hour},
};

fn examples() -> Vec<Mail> {
    let short = Notice {
        has_reference: false,
        ..Notice::default()
    };
    let mut examples: Vec<_> = (1..4).map(|day| short.mail(-24 * day)).collect();
    examples.extend((4..7).map(|day| Notice::default().mail(-24 * day)));
    examples.push(end(-24 * 8));
    examples
}

#[test]
fn a_quiet_mail_names_the_decision_and_undo_brings_it_back() {
    let mailbox = Mailbox::new();
    let decision = mailbox.approve(Act::Quiet, &examples());
    let placement = mailbox.deliver(&Notice::default().mail(1));
    assert_quiet(&placement, "approved");
    assert!(matches!(placement.gate, Some(GateAnswer::Quiet(_))));
    assert!(matches!(
        placement.reasons[0].value,
        ReasonValue::YouDecided {
            act: Act::Quiet,
            ..
        }
    ));

    mailbox.book.undo(decision, hour(2)).expect("undone");
    let placement = mailbox.deliver(&Notice::default().mail(3));
    assert_eq!(placement.place, Place::Unclear);
    assert_eq!(placement.gate, None);
}

#[test]
fn a_trial_only_says_what_would_have_been() {
    let mailbox = Mailbox::new();
    let examples: Vec<_> = examples().iter().map(|it| mailbox.example(it)).collect();
    let before = Mailbox::new().deliver(&Notice::default().mail(1));
    let proposal = mailbox.propose(&examples);
    mailbox.accept(Act::Quiet, proposal, Some(hour(24 * 7)));

    let during = mailbox.deliver(&Notice::default().mail(1));
    assert!(matches!(during.gate, Some(GateAnswer::WouldBeQuiet(_))));
    assert_eq!(during.place, before.place);
    assert_eq!(during.reasons, before.reasons);
    // What is only tried can still be made quiet for good.
    assert_eq!(mailbox.propose(&examples).texts.len(), 2);

    let after = mailbox.deliver(&Notice::default().mail(24 * 8));
    assert_eq!(after.gate, None);
    assert_eq!(after.place, before.place);
    let changed = |it: &letter_attention::Reason| it.value == ReasonValue::ChangedText;
    assert!(!after.reasons.iter().any(changed), "{:?}", after.reasons);
}

/// Spam and "stay visible" hold for the same bounds as quiet.
#[test]
fn every_decision_about_a_text_uses_the_same_match() {
    for (act, place) in [
        (Act::StayVisible, Place::Ordinary),
        (Act::Spam, Place::Spam),
    ] {
        let mailbox = Mailbox::new();
        mailbox.approve(act, &examples());
        for (at, has_reference) in [(1, true), (2, false)] {
            let mail = Notice {
                has_reference,
                ..Notice::default()
            }
            .mail(at);
            let placement = mailbox.deliver(&mail);
            assert_eq!(placement.place, place, "{placement:#?}");
            assert_eq!(placement.gate, None);
        }
        let mut changed = Notice::default().mail(3);
        changed.content.alternatives[0]
            .text
            .push_str("\n\nTell us what you did about it.");
        let placement = mailbox.deliver(&changed);
        assert_eq!(placement.place, Place::Unclear);
        let is_named = placement
            .reasons
            .iter()
            .any(|it| it.value == ReasonValue::ChangedText);
        assert!(is_named, "{:?}", placement.reasons);
    }
}

#[test]
fn the_later_decision_about_a_text_counts() {
    let mailbox = Mailbox::new();
    mailbox.approve(Act::Quiet, &examples());
    let mail = Notice::default().mail(1);
    let keys = mailbox.facts(&mail).prints.into_iter().map(|it| it.key);
    mailbox.decide(1, Act::StayVisible, Target::Text(keys.collect()));

    assert_eq!(mailbox.deliver(&mail).place, Place::Ordinary);
}

/// Approving a text never outweighs what a rule finds in it.
#[test]
fn a_raised_mail_comes_forward_even_with_an_approved_text() {
    let mailbox = Mailbox::new();
    let threat = |at| {
        Mail::plain(
            at,
            "Your invoice",
            "Your invoice of 12 EUR is overdue. Your server will be suspended within 24 hours if \
             it is not paid.",
        )
    };
    let deaf = Mailbox::deaf();
    let examples: Vec<_> = (1..4).map(|day| deaf.example(&threat(-24 * day))).collect();
    mailbox.accept(Act::Quiet, deaf.propose(&examples), None);

    let placement = mailbox.deliver(&threat(1));
    assert_refused(&placement, Proven::IsNotRaised, "a threat");
    assert_eq!(placement.reasons[0].rule, Rule::Loss);
}

/// An answer to the user's own mail and mail of a person he writes to.
#[test]
fn mail_that_concerns_the_user_himself_is_never_quiet() {
    use letter_attention::Relation;
    let mailbox = Mailbox::new();
    mailbox.approve(Act::Quiet, &examples());

    let answer = mailbox.deliver_as(&Notice::default().mail(1), |facts| {
        facts.answers = Some(hour(0));
    });
    let friend = mailbox.deliver_as(&Notice::default().mail(2), |facts| {
        facts.sender.relation = Relation::KnownPerson { times_written: 3 };
    });

    for placement in [answer, friend] {
        assert_ne!(placement.place, Place::Quiet);
        let refused = GateAnswer::Refused(Proven::IsNotRaised);
        assert_eq!(placement.gate, Some(refused));
    }
}
