//! What ends a wait, and what only looks like an answer (7.10).

use letter_attention::{Act, AlertCause, CaseState, Place, ReasonValue, Rule, Standing, Target};

use crate::{
    mail::{Mail, hour},
    world::{FRIEND, World, raises, says},
};

const REGISTRAR: &str = "desk@registrar.example";
const MIRA: &str = "mira@freemail.example";

fn automatic(text: &str, sent: &Mail, at: i64) -> Mail {
    let mut mail = Mail::new(REGISTRAR, hour(at), "Re: transfer", text).answering(sent);
    mail.content.auto_submitted = Some("auto-replied".into());
    mail
}

#[test]
fn receipts_and_absence_notes_do_not_end_a_wait_and_the_answer_does() {
    let world = World::new();
    world.knows(REGISTRAR, Standing::Proven, FRIEND);
    let asked = Mail::new(REGISTRAR, hour(0), "transfer", "Which code do you need?");
    world.deliver(&asked);
    let sent = Mail::sent(REGISTRAR, hour(1), "Re: transfer").in_thread_of(&asked);
    world.put(&asked, CaseState::Later, hour(1));
    world.deliver(&sent);

    let texts = [
        "We have received your request. Without an answer it will be closed.",
        "I am away until Monday. Is it urgent?",
    ];
    for (at, text) in texts.into_iter().enumerate() {
        let at = 2 + i64::try_from(at).expect("small");
        let placement = world.deliver(&automatic(text, &sent, at));
        assert_eq!(placement.place, Place::Later, "{text}");
        assert!(placement.alert.is_none());
        let is_receipt = says(
            &placement.reasons,
            Rule::Case,
            &ReasonValue::AutomaticAnswer,
        );
        assert!(is_receipt, "{:?}", placement.reasons);
        assert_eq!(world.case_of(&asked).state, CaseState::Later);
    }

    let answer =
        Mail::new(REGISTRAR, hour(9), "Re: transfer", "Here is the code.").answering(&sent);
    let placement = world.deliver(&answer);
    assert_eq!(placement.place, Place::NeedsMe);
    let is_awaited = says(
        &placement.reasons,
        Rule::MyThread,
        &ReasonValue::AwaitedAnswer,
    );
    assert!(is_awaited);
    let cause = placement.alert.map(|alert| alert.cause);
    assert_eq!(cause, Some(AlertCause::AwaitedAnswer));
    assert_eq!(world.case_of(&asked).state, CaseState::NeedsMe);
}

#[test]
fn a_mail_put_away_without_a_case_waits_as_well() {
    let world = World::new();
    world.knows(REGISTRAR, Standing::Proven, FRIEND);
    let sent = Mail::sent(REGISTRAR, hour(0), "transfer");
    world.decide(hour(0), Act::Later, Target::Mail(sent.key()));

    let receipt = automatic("We have received your request.", &sent, 1);
    let placement = world.deliver(&receipt);
    assert_eq!(placement.place, Place::Ordinary);
    assert!(placement.alert.is_none());

    let answer = Mail::new(REGISTRAR, hour(5), "Re: transfer", "Done.").answering(&sent);
    let placement = world.deliver(&answer);
    assert_eq!(placement.place, Place::NeedsMe);
    assert!(raises(&placement, Rule::MyThread));
    assert!(world.case_of(&answer).messages.contains(&answer.key()));
}

#[test]
fn the_person_may_answer_in_a_new_thread() {
    let world = World::new();
    world.knows(MIRA, Standing::Proven, FRIEND);
    let asked = Mail::new(MIRA, hour(0), "tent", "Do you need the tent?");
    world.deliver(&asked);
    world.put(&asked, CaseState::Later, hour(1));

    let placement = world.deliver(&Mail::new(
        MIRA,
        hour(8),
        "I found it",
        "It is in the shed.",
    ));

    assert_eq!(placement.place, Place::NeedsMe);
    assert_eq!(world.case_of(&asked).state, CaseState::NeedsMe);
}

#[test]
fn a_reply_that_names_no_mail_joins_the_open_case_of_its_title() {
    let world = World::new();
    world.knows(MIRA, Standing::Proven, FRIEND);
    let asked = Mail::new(MIRA, hour(0), "Checkout is down", "Can you look at it?");
    world.deliver(&asked);
    let again = Mail::new(
        MIRA,
        hour(3),
        "Re: Checkout is down",
        "How long will it take?",
    );
    let other = Mail::new(MIRA, hour(4), "Re: tent", "Can you bring it?");

    assert_eq!(world.deliver(&again).place, Place::NeedsMe);
    assert_eq!(world.case_of(&again).id, world.case_of(&asked).id);
    world.deliver(&other);
    assert_ne!(world.case_of(&other).id, world.case_of(&asked).id);
}

#[test]
fn a_receipt_that_threatens_is_no_receipt() {
    let world = World::new();
    world.knows(REGISTRAR, Standing::Proven, FRIEND);
    let sent = Mail::sent(REGISTRAR, hour(0), "transfer");
    let text = "We have received a complaint. The domain will be suspended.";

    assert_eq!(
        world.deliver(&automatic(text, &sent, 1)).place,
        Place::NeedsMe
    );
}

#[test]
fn my_reply_settles_a_question_but_not_a_stated_loss() {
    let world = World::new();
    world.knows(MIRA, Standing::Proven, FRIEND);
    let question = Mail::new(MIRA, hour(0), "Friday", "Does Friday suit you?");
    let threat = Mail::new(crate::mail::HOST, hour(0), "web-1", "It will be suspended.");
    for (mail, state) in [(&question, CaseState::Done), (&threat, CaseState::NeedsMe)] {
        world.deliver(mail);
        let from = mail.content.sender().email;
        world.deliver(&Mail::sent(&from, hour(2), "Re: it").in_thread_of(mail));
        assert_eq!(world.case_of(mail).state, state);
    }
}

/// The user chose "keep it on Now". The copy in Sent knows nothing of that.
#[test]
fn an_answer_written_here_leaves_the_case_to_what_was_chosen() {
    let world = World::new();
    world.knows(MIRA, Standing::Proven, FRIEND);
    let question = Mail::new(MIRA, hour(0), "Friday", "Does Friday suit you?");
    world.deliver(&question);
    let answer = Mail::sent(MIRA, hour(2), "Re: Friday").in_thread_of(&question);
    let name = answer.content.message_id.clone().expect("a name");
    let answers = &world.book.answers;
    let case = world.case_of(&question).id;
    answers.lock().expect("answers").push((case, name));
    for _ in ["it comes", "it is judged again"] {
        world.deliver(&answer);
        assert_eq!(world.case_of(&question).state, CaseState::NeedsMe);
    }
}
