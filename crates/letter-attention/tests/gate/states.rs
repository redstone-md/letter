//! Notices that report a state: a beginning is only quiet with a known end.

use letter_attention::{Act, Example, Hindrance, Proven};

use crate::{
    notices::{Notice, end},
    world::{Mail, Mailbox, assert_quiet, assert_refused},
};

fn examples(mailbox: &Mailbox, mail: impl Fn(i64) -> Mail) -> Vec<Example> {
    let days = 1..4;
    days.map(|day| mailbox.example(&mail(-24 * day))).collect()
}

#[test]
fn trouble_without_a_known_end_is_never_quiet() {
    let mailbox = Mailbox::new();
    let starts = examples(&mailbox, |at| Notice::default().mail(at));
    let alone = mailbox.propose(&starts);
    assert_eq!(alone.texts[0].hindrance, Some(Hindrance::UnknownEnd));
    assert!(!alone.texts[0].is_ticked);

    mailbox.accept(Act::Quiet, alone, None);
    let placement = mailbox.deliver(&Notice::default().mail(1));
    assert_refused(&placement, Proven::HasItsEnd, "nobody watches");
}

#[test]
fn a_pair_is_quiet_from_its_beginning_to_its_end() {
    let mailbox = Mailbox::new();
    let mut both = examples(&mailbox, |at| Notice::default().mail(at));
    both.extend(examples(&mailbox, |at| end(at + 1)));
    let pair = mailbox.propose(&both);
    assert_eq!(pair.texts.len(), 2);
    assert!(pair.texts.iter().all(|text| text.is_ticked), "{pair:#?}");
    mailbox.accept(Act::Quiet, pair, None);

    let start = mailbox.deliver(&Notice::default().mail(1));
    assert_quiet(&start, "the beginning");
    assert_quiet(&mailbox.deliver(&end(2)), "the end");
}

/// Two servers in one mail: nobody could tell when both are well again.
#[test]
fn a_state_of_several_things_is_never_quiet() {
    let mailbox = Mailbox::new();
    let several = |at| {
        let text = "Dear Alex,\n\nWe have just detected an attack on 192.0.2.1 and \
                    198.51.100.9.\n\nCustomer support Mon-Fri 8:00-20:00.";
        Mail::plain(at, "Attack detected on 192.0.2.1 and 198.51.100.9", text)
    };
    let mut mails = examples(&mailbox, several);
    mails.extend(examples(&mailbox, |at| end(at + 1)));
    let mut proposal = mailbox.propose(&mails);
    proposal.texts.retain(|it| it.text.label.contains(" and "));
    assert_eq!(proposal.texts[0].hindrance, Some(Hindrance::UnclearState));
    assert!(!proposal.texts[0].is_ticked);

    mailbox.accept(Act::Quiet, proposal, None);
    let placement = mailbox.deliver(&several(1));
    assert_refused(&placement, Proven::HasItsEnd, "two things");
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
