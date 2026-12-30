//! What a mail is allowed by repetition, or by the way it took, never makes it
//! quiet. Both only leave it in the list of all mail.

use letter_attention::{Act, GateAnswer, Place, Proven, Target};

use crate::world::{Mail, Mailbox, assert_quiet, assert_refused, plain};

const DAY: i64 = 24;

fn issue(at: i64, text: &str) -> Mail {
    let subject = "The letter of the house";
    Mail::from("editor@weekly.example", at, subject, vec![plain(text)]).newsletter()
}

/// The same newsletter every day, long enough to be a habit.
fn after_issues(text: &str) -> Mailbox {
    let mailbox = Mailbox::new();
    for day in 1..20 {
        mailbox.deliver(&issue(day * DAY, text));
    }
    mailbox
}

#[test]
fn a_demand_that_always_comes_is_not_quiet_by_the_general_consent() {
    let text = "Hello neighbours,\n\nplease send us the reading of your meter by Friday.\n\n\
                Have a nice week.";
    let mailbox = after_issues(text);
    let before = mailbox.deliver(&issue(20 * DAY, text));
    assert_eq!(before.place, Place::Ordinary, "{before:#?}");

    mailbox.decide(20 * DAY + 1, Act::Quiet, Target::every_newsletter());
    let placement = mailbox.deliver(&issue(21 * DAY, text));
    assert_ne!(placement.place, Place::Quiet, "{placement:#?}");
}

#[test]
fn a_loss_that_is_always_stated_still_speaks_against_an_approval() {
    let text = "Hello neighbours,\n\nthe bridge over the river will be closed on \
                Friday.\n\nHave a nice week.";
    let mailbox = after_issues(text);
    let deaf = Mailbox::deaf();
    let examples: Vec<_> = (1..4)
        .map(|day| deaf.example(&issue(day * DAY, text)))
        .collect();
    mailbox.accept(Act::Quiet, deaf.propose(&examples), None);

    let placement = mailbox.deliver(&issue(21 * DAY, text));
    assert_ne!(placement.place, Place::Quiet, "{placement:#?}");
    let refused = GateAnswer::Refused(Proven::IsNotRaised);
    assert_eq!(placement.gate, Some(refused));
}

#[test]
fn the_usual_way_of_an_unsigned_server_is_no_proof_for_the_gate() {
    let report = |day: i64| {
        let text = "The copy of the night is done.\n\nNothing was left out.";
        Mail::from(
            "root@vps2.pinefold.example",
            day * DAY,
            "Copy",
            vec![plain(text)],
        )
    };
    let mailbox = Mailbox::new();
    for day in 1..20 {
        mailbox.deliver(&report(day).unproven());
    }
    let keys = mailbox.facts(&report(20).unproven()).prints;
    let text = Target::Text(keys.into_iter().map(|print| print.key).collect());
    mailbox.decide(20 * DAY, Act::StayVisible, text.clone());
    let placement = mailbox.deliver(&report(21).unproven());
    assert_eq!(placement.place, Place::Ordinary, "{placement:#?}");

    mailbox.decide(21 * DAY + 1, Act::Quiet, text);
    let placement = mailbox.deliver(&report(22).unproven());
    assert_ne!(placement.place, Place::Quiet, "{placement:#?}");

    let signed: Vec<_> = (1..4).map(|day| mailbox.example(&report(day))).collect();
    mailbox.accept(Act::Quiet, mailbox.propose(&signed), None);
    let placement = mailbox.deliver(&report(23).unproven());
    assert_ne!(placement.place, Place::Quiet, "{placement:#?}");
    let refused = GateAnswer::Refused(Proven::IsTheSender);
    assert_eq!(placement.gate, Some(refused));
}

/// The gate knows the numbers that say something by themselves.
#[test]
fn nearly_all_and_a_missing_part_are_no_usual_numbers() {
    for (usual, other, news) in [
        ("web-1 41 %", "web-2 58 %", "web-1 97 %"),
        ("4 of 4 disks", "6 of 6 disks", "3 of 4 disks"),
        ("9 min 9 s", "7 min 40 s", "0 %"),
    ] {
        let of = |at, value: &str| {
            let text = format!("The report of the night says {value} for this machine today.");
            Mail::plain(at, "Nightly report", &text)
        };
        let mailbox = Mailbox::deaf();
        let examples: Vec<_> = (1..4).map(|day| of(-DAY * day, usual)).collect();
        mailbox.approve(Act::Quiet, &examples);
        assert_quiet(&mailbox.deliver(&of(1, other)), other);
        let placement = mailbox.deliver(&of(2, news));
        assert_refused(&placement, Proven::HasOnlyKnownSentences, news);
    }
}

/// Short lines under a changing title are a known frame for the list of all
/// mail. For the gate each of them belongs to the title it stands under.
#[test]
fn a_frame_known_only_by_its_short_lines_is_not_quiet() {
    let of = |day: i64, title: &str| {
        let text = format!("{title}\n\nTell friends\n\nSee you");
        issue(day * DAY, &text)
    };
    let mailbox = Mailbox::new();
    mailbox.deliver(&of(1, "What do you think of the old maps in the museum?"));
    let next = "Which bread do the villages by the river bake best?";
    let before = mailbox.deliver(&of(8, next));
    assert_eq!(before.place, Place::Ordinary, "{before:#?}");

    let mailbox = Mailbox::new();
    mailbox.deliver(&of(1, "What do you think of the old maps in the museum?"));
    mailbox.decide(DAY + 1, Act::Quiet, Target::every_newsletter());
    let placement = mailbox.deliver(&of(8, next));
    assert_ne!(placement.place, Place::Quiet, "{placement:#?}");
}

/// The mask of an approved text hides its numbers. One that is unlike all
/// earlier ones was never approved.
#[test]
fn an_approved_text_with_an_unusual_number_stays_in_sight() {
    let report = |day: i64, size: &str| {
        let text = format!("The copy of the night is done.\n\nStored: {size} GB");
        let subject = "Copy";
        Mail::from(
            "root@vps2.pinefold.example",
            day * DAY,
            subject,
            vec![plain(&text)],
        )
    };
    let mailbox = Mailbox::new();
    let sizes = ["212", "213", "213", "214", "215"];
    let seen: Vec<_> = (1..)
        .zip(sizes)
        .map(|(day, size)| report(day, size))
        .collect();
    for mail in &seen {
        mailbox.deliver(mail);
    }
    let examples: Vec<_> = seen.iter().map(|mail| mailbox.example(mail)).collect();
    mailbox.accept(Act::Quiet, mailbox.propose(&examples), None);

    assert_quiet(&mailbox.deliver(&report(6, "216")), "a usual number");
    let placement = mailbox.deliver(&report(7, "1"));
    assert_eq!(placement.place, Place::Unclear, "{placement:#?}");
    let refused = GateAnswer::Refused(Proven::IsNotRaised);
    assert_eq!(placement.gate, Some(refused));
}
