//! What newer rules read out of the mail that opened a case.

use letter_attention::{Case, Deadline, DeadlineBasis, Quote, Relation, Standing};
use letter_core::SourceRange;

use crate::{
    mail::{HOST, Mail, hour},
    world::World,
};

/// The words where they stand in the text of `mail`.
fn quoted(mail: &Mail, words: &str) -> Quote {
    let part = &mail.content.alternatives[0];
    let start = part.text.find(words).expect("the words are in the text");
    Quote {
        text: words.into(),
        source: SourceRange {
            part: part.kind.into(),
            start,
            end: start + words.len(),
        },
    }
}

fn due(quote: Quote, basis: DeadlineBasis) -> Deadline {
    Deadline {
        at: Some(hour(3)),
        other_reading: None,
        basis,
        is_uncertain: false,
        quote,
    }
}

/// The case of `mail` as older rules or the user left it, judged again.
fn judged_again(world: &World, mail: &Mail, change: impl FnOnce(&mut Case)) -> Case {
    world.deliver(mail);
    let id = world.case_of(mail).id;
    {
        let mut cases = world.book.cases.lock().expect("cases");
        change(cases.iter_mut().find(|case| case.id == id).expect("it"));
    }
    world.deliver(mail);
    world.case_of(mail)
}

#[test]
fn what_no_rule_reads_any_more_goes() {
    let world = World::new();
    let mail = Mail::new(HOST, hour(0), "Job", "The key expires, done in 3 minutes.");
    let case = judged_again(&world, &mail, |case| {
        case.content.due = Some(due(quoted(&mail, "in 3 minutes"), DeadlineBasis::On));
    });
    assert_eq!(case.content.due, None);

    let mail = Mail::new(HOST, hour(1), "Form", "Send us the form by 15 January.");
    let case = judged_again(&world, &mail, |case| {
        case.content.consequence = Some(quoted(&mail, "the form"));
    });
    assert_eq!(case.content.consequence, None);
    assert!(case.content.due.is_some());
}

#[test]
fn a_date_of_the_user_or_of_another_mail_stays() {
    let world = World::new();
    let mail = Mail::new(HOST, hour(0), "Job", "The key expires, done in 3 minutes.");
    let own = due(quoted(&mail, "in 3 minutes"), DeadlineBasis::SetByUser);
    let mut elsewhere = quoted(&mail, "in 3 minutes");
    elsewhere.text = "by 9 January".into();
    let of_another = due(elsewhere, DeadlineBasis::By);

    for standing in [own, of_another] {
        let case = judged_again(&world, &mail, |case| {
            case.content.due = Some(standing.clone());
        });
        assert_eq!(case.content.due, Some(standing));
    }
}

/// Such a sender sets no date in an update, which is no sign of a mistake.
#[test]
fn a_true_date_stays_when_its_sender_is_not_known_any_more() {
    let world = World::new();
    let mail = Mail::new(HOST, hour(0), "Form", "Send us the form by 15 January.");
    let before = {
        world.deliver(&mail);
        world.case_of(&mail).content.due
    };
    assert!(before.is_some());
    world.knows(HOST, Standing::Proven, Relation::New);
    world.deliver(&mail);
    assert_eq!(world.case_of(&mail).content.due, before);
}
