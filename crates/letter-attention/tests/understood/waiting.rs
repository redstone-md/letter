//! Help desks send answers with the mark of a machine.

use letter_attention::{Act, CaseState, Place, Target};
use letter_core::{AccountId, MessageKey};

use crate::{
    TODAY, knows,
    letters::{HOST, Letter, TICKETS},
    world::{ME, Mailbox, hour},
};

const QUESTIONS: [&str; 2] = [
    "Hello, we received your request and Mia looked at it. Which of the two servers sends the \
     mail? Please tell us.",
    "Ваш запрос получен, инженер осмотрел сервер. Какой из двух дисков можно заменить? \
     Подтвердите, пожалуйста.",
];
const NEWS: &str = "We received your request. The technician replaced the second disk tonight, \
                    but the first one makes strange noises as well and will not last long.";
const RECEIPT: &str = "We have received your request. A colleague will answer as soon as possible. \
                       Please keep the ticket number in the subject.";

fn answer(sent: &Letter, text: &str) -> Letter {
    let mut answer = Letter::new(HOST, hour(TODAY + 3), "Re: web-7", text).answering(sent);
    answer.content.auto_submitted = Some("auto-generated".into());
    answer
}

#[test]
fn an_answer_marked_as_automatic_ends_the_wait_and_a_receipt_does_not() {
    for state in [CaseState::Later, CaseState::Done] {
        for (text, expected) in [
            (QUESTIONS[0], CaseState::NeedsMe),
            (QUESTIONS[1], CaseState::NeedsMe),
            (NEWS, CaseState::NeedsMe),
            (RECEIPT, state),
        ] {
            let mailbox = Mailbox::new(true);
            knows(&mailbox, HOST);
            let ticket = TICKETS[0].letter("417", hour(TODAY));
            mailbox.deliver(&ticket);
            let sent = mailbox.wrote_to(HOST, hour(TODAY + 1)).answering(&ticket);
            mailbox.put(&ticket, state, hour(TODAY + 2));

            let placement = mailbox.deliver(&answer(&sent, text));

            assert_eq!(
                mailbox.case_of(&ticket).state,
                expected,
                "{state:?}: {text}"
            );
            assert_eq!(
                placement.alert.is_some(),
                expected == CaseState::NeedsMe,
                "{text}"
            );
        }
    }
}

#[test]
fn a_question_marked_as_automatic_is_an_answer_without_a_case_as_well() {
    for is_awaited in [true, false] {
        for text in QUESTIONS {
            let mailbox = Mailbox::new(true);
            knows(&mailbox, HOST);
            let sent = mailbox.wrote_to(HOST, hour(TODAY));
            if is_awaited {
                let key = MessageKey::of(AccountId::from_address(ME), &sent.content);
                mailbox.decide(hour(TODAY + 1), Act::Later, Target::Mail(key));
            }
            let placement = mailbox.deliver(&answer(&sent, text));
            assert_eq!(placement.place, Place::NeedsMe, "{is_awaited}: {text}");
        }
    }
}
