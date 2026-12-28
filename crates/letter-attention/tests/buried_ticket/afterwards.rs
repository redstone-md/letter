//! What ends a ticket, and what only looks like an end or an answer.

use letter_attention::{CaseState, ClosedBy, Place, ReasonValue};

use crate::{
    after_notices,
    letters::{HOST, Letter, TICKETS},
    world::{Mailbox, hour},
};

const ARRIVAL: i64 = 31 * 24;

/// A mailbox with one open ticket, number 417.
fn with_ticket() -> (Mailbox, Letter) {
    let mailbox = Mailbox::new(true);
    after_notices(&mailbox, None);
    let ticket = TICKETS[0].letter("417", hour(ARRIVAL));
    assert_eq!(mailbox.deliver(&ticket).place, Place::NeedsMe);
    (mailbox, ticket)
}

fn news(text: &str) -> Letter {
    Letter::new(HOST, hour(ARRIVAL + 5), "Abuse report [Ticket#417]", text)
}

#[test]
fn a_past_fact_closes_the_case_in_four_languages() {
    let endings = [
        "Ticket #417 has been closed. Thank you.",
        "Тикет №417 закрыт. Спасибо.",
        "Тікет №417 закрито. Дякуємо.",
        "Ticket č. 417 byl uzavřen. Děkujeme.",
    ];
    for text in endings {
        let (mailbox, ticket) = with_ticket();
        let placement = mailbox.deliver(&news(text));

        assert_eq!(placement.place, Place::Ordinary, "{text}: {placement:#?}");
        let case = mailbox.case_of(&ticket);
        assert_eq!(case.state, CaseState::Done, "{text}");
        assert_eq!(case.closed, Some((hour(ARRIVAL + 5), ClosedBy::Them)));
    }
}

#[test]
fn a_condition_or_a_threat_keeps_the_case_open() {
    let texts = [
        "This ticket will be closed if we do not hear from you.",
        "Ticket #417 closed: no answer received, the IP address has been locked.",
        "Тикет будет закрыт, если вы не ответите.",
        "Тикет №417 закрыт: ответа не было, IP-адрес заблокирован.",
        "Тікет буде закрито, якщо ви не відповісте.",
        "Тікет №417 закрито: відповіді не було, IP-адресу заблоковано.",
        "Ticket bude uzavřen, pokud neodpovíte.",
        "Ticket č. 417 uzavřen: neobdrželi jsme odpověď, IP adresa byla zablokována.",
    ];
    for text in texts {
        let (mailbox, ticket) = with_ticket();
        let placement = mailbox.deliver(&news(text));

        assert_eq!(placement.place, Place::NeedsMe, "{text}: {placement:#?}");
        assert!(placement.alert.is_some(), "{text}");
        assert_eq!(mailbox.case_of(&ticket).state, CaseState::NeedsMe, "{text}");
    }
}

#[test]
fn a_receipt_does_not_end_the_wait_and_the_answer_does() {
    let (mailbox, ticket) = with_ticket();
    let mut reply = mailbox.wrote_to(HOST, hour(ARRIVAL + 1)).answering(&ticket);
    reply.at = hour(ARRIVAL + 2);
    reply.content.message_id = Some("reply@me.example".into());
    reply.content.subject = "Re: Abuse report [Ticket#417]".into();
    mailbox.deliver(&reply);
    mailbox.put(&ticket, CaseState::Later, hour(ARRIVAL + 2));

    let receipts = [
        (
            "auto-replied",
            "We have received your request and will get back to you.",
        ),
        ("auto-replied", "I am out of the office until Monday."),
        (
            "auto-generated",
            "Мы получили ваше обращение и скоро ответим.",
        ),
    ];
    for (at, (mark, text)) in (3..).zip(receipts) {
        let mut receipt = Letter::new(
            HOST,
            hour(ARRIVAL + at),
            "Re: Abuse report [Ticket#417]",
            text,
        )
        .answering(&reply);
        receipt.content.auto_submitted = Some(mark.into());
        let placement = mailbox.deliver(&receipt);
        assert_eq!(placement.place, Place::Later, "{text}: {placement:#?}");
        assert!(placement.alert.is_none(), "{text}");
        assert_eq!(mailbox.case_of(&ticket).state, CaseState::Later, "{text}");
    }

    let answer = Letter::new(
        HOST,
        hour(ARRIVAL + 20),
        "Re: Abuse report [Ticket#417]",
        "Thank you, we forwarded your statement to the complainant.",
    )
    .answering(&reply);
    let placement = mailbox.deliver(&answer);

    assert_eq!(placement.place, Place::NeedsMe);
    assert!(placement.alert.is_some());
    let is_awaited = placement
        .reasons
        .iter()
        .any(|reason| reason.value == ReasonValue::AwaitedAnswer);
    assert!(is_awaited, "{:#?}", placement.reasons);
    assert_eq!(mailbox.case_of(&ticket).state, CaseState::NeedsMe);
}
