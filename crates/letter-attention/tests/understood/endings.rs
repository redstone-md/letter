//! A mail that closes a ticket says that and nothing else.

use letter_attention::{CaseState, Place};

use crate::{
    TODAY, at_once_or_soon, knows,
    letters::{HOST, Letter, TICKETS},
    world::{Mailbox, hour},
};

const SUBJECT: &str = "Re: Complaint [Ticket#417]";

/// Ticket 417 is open, and `text` comes six hours later.
fn after_ticket(text: &str) -> (CaseState, bool) {
    let mailbox = Mailbox::new(true);
    knows(&mailbox, HOST);
    let ticket = TICKETS[0].letter("417", hour(TODAY));
    assert_eq!(mailbox.deliver(&ticket).place, Place::NeedsMe);
    let news = Letter::new(HOST, hour(TODAY + 6), SUBJECT, text);
    let placement = mailbox.deliver(&news);
    (mailbox.case_of(&ticket).state, at_once_or_soon(&placement))
}

#[test]
fn an_ending_with_other_news_beside_it_closes_nothing() {
    for text in [
        "Ticket #417 has been closed because nobody answered. We null-routed web-1 this morning.",
        "Ticket #417 has been closed. Your server stays off until you get in touch.",
        "Ticket #417 has been closed. The machine is no longer reachable from outside.",
        "Ticket #417 has been closed. The rack goes to the recycling yard next week.",
        "Ticket #417 has been closed. We pulled the plug on web-1 at noon.",
        "Ticket #417 closed. The deposit will not be refunded.",
        "Ticket #417 has been closed. Please send us the signed form.",
        "Тикет №417 закрыт. Сервер останется выключенным, пока вы не свяжетесь с нами.",
        "Тикет №417 закрыт. Стойку завтра увезут на утилизацию.",
        "Тікет №417 закрито. Стійку завтра вивезуть на утилізацію.",
        "Ticket č. 417 byl uzavřen. Stroj zítra odvezeme do šrotu.",
    ] {
        let (state, is_loud) = after_ticket(text);
        assert_eq!(state, CaseState::NeedsMe, "{text}");
        assert!(is_loud, "{text}");
    }
}

#[test]
fn courtesy_beside_an_ending_does_not_keep_the_case_open() {
    for text in [
        "Dear Mr Novak,\n\nyour ticket #417 has been closed. Thank you for your patience.\n\nKind \
         regards\nAnna Berg\nHost Nord support team",
        "Hello,\n\nthe problem has been resolved and ticket #417 is closed. If you have any \
         questions, feel free to contact us.\n\nBest regards\nHost Nord",
        "Ticket #417 has been resolved. If you need further help, reply to this message to reopen \
         the ticket.",
        "Здравствуйте!\n\nВаш тикет №417 закрыт. Спасибо за обращение.\n\nС уважением,\nслужба \
         поддержки Host Nord",
        "Вітаємо!\n\nВаш тікет №417 закрито. Дякуємо за терпіння.\n\nЗ повагою,\nслужба \
         підтримки Host Nord",
        "Dobrý den, tiket č. 417 jsme uzavřeli. Přejeme hezký den.",
        "Добрый день! Заявку №417 мы закрыли. Желаем хорошего дня!",
        "Dobrý den,\n\nváš ticket č. 417 byl uzavřen. Děkujeme za trpělivost.\n\nS \
         pozdravem\ntým podpory Host Nord",
    ] {
        assert_eq!(after_ticket(text), (CaseState::Done, false), "{text}");
    }
}
