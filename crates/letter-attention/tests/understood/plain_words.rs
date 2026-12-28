//! Pressing mail without any of the usual words, and usual words without need.

use letter_attention::Place;

use crate::{
    TODAY, assert_silent, knows,
    letters::Letter,
    world::{Mailbox, hour},
};

const FROM: &str = "office@tidewell-house.example";

fn deliver(text: &str) -> letter_attention::Placement {
    let mailbox = Mailbox::new(true);
    knows(&mailbox, FROM);
    mailbox.deliver(&Letter::new(FROM, hour(TODAY), "House", text))
}

#[test]
fn a_known_sender_who_waits_for_me_is_not_ordinary() {
    for text in [
        "Without your ok we cannot print the covers.",
        "We are closed today, keep the children at home.",
        "The client wants to know whether we make it.",
        "Klient odmítá zaplatit a chce od nás vysvětlení.",
        "Doporučujeme zahájit léčbu.",
        "Без твоего согласия файлы не уйдут.",
        "Решение об отказе лежит в кабинете.",
        "Клієнт хоче знати, чи встигнемо.",
        "Сьогодні ми зачинені, залиште дітей вдома.",
    ] {
        assert_ne!(deliver(text).place, Place::Ordinary, "{text}");
    }
}

#[test]
fn what_others_lost_or_the_mail_settles_itself_rings_nobody() {
    for text in [
        "The booking was cancelled by the customer.",
        "Rezervace zrušena klientem.",
        "Заказ отменён покупателем.",
        "Бронювання скасовано гостем.",
        "Menza bude zavřená.",
        "We could not charge Leo Hart: the payment failed. You don't have to do anything.",
        "The attack on your server has ended.",
        "Your plan was renewed for one year. Automatic renewal stays on.",
    ] {
        assert_silent(&deliver(text), text);
    }
}
