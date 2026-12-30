//! What makes an organisation a provider, and what a code is.

use letter_attention::{AlertCause, AlertSort, Place, ReasonValue};
use letter_core::DeliveryFailure;

use crate::{
    TODAY, at_once_or_soon, knows,
    letters::Letter,
    newsletter,
    world::{Mailbox, hour},
};

const SHOP: &str = "noreply@shoes-shop.example";
const NEWS: &str = "The autumn collection is here. It was made in a small workshop near the sea.";

/// Where the next newsletter of the shop goes, after `letter`.
fn newsletter_after(letters: &[Letter]) -> Place {
    let mailbox = Mailbox::new(true);
    knows(&mailbox, SHOP);
    for letter in letters {
        mailbox.deliver(letter);
    }
    // Without the marks of a newsletter, so that a watched sender would show,
    // and for the second time: whatever is new shows anyway.
    let [_, again] = [TODAY + 50, TODAY + 60].map(|day| {
        let mut news = newsletter(SHOP, day, "Autumn", NEWS);
        news.content.bulk = Default::default();
        mailbox.deliver(&news).place
    });
    again
}

#[test]
fn neither_a_forgery_nor_a_sign_in_notice_makes_a_provider() {
    let forged = Letter::new(
        SHOP,
        hour(TODAY),
        "Firewall",
        "The firewall of your server web-1 was restarted.",
    );
    let sign_in = Letter::new(
        SHOP,
        hour(TODAY),
        "New sign-in",
        "New sign-in to your account from IP address 192.0.2.77 in Prague. If this was you, there \
         is nothing to do.",
    );
    let game = newsletter(
        SHOP,
        TODAY,
        "New season",
        "Pick a server and start a raid with your friends.",
    );
    assert_eq!(newsletter_after(&[]), Place::Ordinary);
    assert_eq!(
        newsletter_after(&[forged.clone().unproven()]),
        Place::Ordinary
    );
    assert_eq!(newsletter_after(&[sign_in]), Place::Ordinary);
    assert_eq!(newsletter_after(&[game]), Place::Ordinary);
    // Mail about an own server does.
    assert_eq!(newsletter_after(&[forged]), Place::Unclear);
}

fn rings_for_code(text: &str) -> bool {
    let mailbox = Mailbox::new(true);
    let letter = Letter::new(SHOP, hour(TODAY), "Information", text);
    let alert = mailbox.deliver(&letter).alert;
    alert.is_some_and(|alert| alert.cause == AlertCause::Code && alert.sort == AlertSort::AtOnce)
}

#[test]
fn only_a_number_that_a_code_phrase_names_is_a_one_time_code() {
    for text in [
        "Your verification code is 482913.",
        "Your code is 4829. It is valid for ten minutes.",
        "482 913 is your sign-in code.",
        "Use this one-time code to log in:\n\n739201",
        "Security code: 2027",
        "Ihr Bestätigungscode lautet 482913.",
        "Votre code de connexion : 418 207",
        "Tavs vienreizējais kods: 704 318",
        "Код подтверждения: 482913",
        "Ваш код 4829. Никому его не сообщайте.",
        "Ваш код підтвердження: 482913",
        "Váš ověřovací kód je 482913.",
        "Jednorázový kód: 4829",
        "To open the locker app, use the verification code 482913.",
    ] {
        assert!(rings_for_code(text), "{text}");
    }
    for text in [
        "Your order 48213 is on its way. The verification of your address is complete.",
        "Koden til nøgleboksen er 4417, og der er brænde i skuret.",
        "Ihr Gutscheincode lautet 482913.",
        "We deliver to postal code 11000. Verification of the address takes a day.",
        "Your code SPRING works for orders above 1500 CZK.",
        "Kód zboží 48213, cena 1500 Kč.",
        "Код товару 48213, сума 1500 грн.",
        "Код товара 48213, сумма 1500 рублей.",
        "Статья 1549 налогового кодекса изменилась.",
        "Claim your one-time bonus of 5000 EUR.",
        "A one-time payment of 1200 CZK was made.",
        "Our dress code since 2024 is casual.",
        "The parcel is in locker 7 until Friday. Your code is 482913.",
        "Ihre Sendung liegt in der Packstation bereit. Der Code lautet 482913.",
        "Посылка ждёт в постамате. Ваш код: 482913",
    ] {
        assert!(!rings_for_code(text), "{text}");
    }
}

fn returned(number: i64, explanation: &str) -> Letter {
    let from = "mailer-daemon@me.example";
    let mut letter = Letter::new(from, hour(TODAY + number), "Undelivered", "See below.");
    letter.content.failure = Some(DeliveryFailure {
        message_id: Some("mine@me.example".into()),
        recipient: Some("bob@example.org".into()),
        status: "5.2.2".into(),
        explanation: explanation.into(),
    });
    letter
}

#[test]
fn an_unproven_report_of_a_returned_mail_shows_no_words_of_its_sender() {
    let mailbox = Mailbox::new(true);
    let sent = mailbox.wrote_to("bob@example.org", hour(TODAY - 1));
    let words = "Your mailbox is full, open http://bad.example";
    let placements = [1, 2].map(|number| {
        let report = returned(number, words).unproven().answering(&sent);
        mailbox.deliver(&report)
    });
    let shown = ReasonValue::NotDelivered("5.2.2 bob@example.org".into());
    for placement in &placements {
        let mut values = placement.reasons.iter().map(|reason| &reason.value);
        assert!(values.any(|value| *value == shown), "{placement:#?}");
    }
    let marks = placements.map(|placement| placement.alert.map(|alert| alert.mark));
    assert_eq!(marks[0], marks[1]);
}

#[test]
fn harmless_service_mail_rings_nobody() {
    for text in [
        "As you asked, we cancelled your subscription. You can come back at any time.",
        "Your booking 482134 is confirmed. Bookings can be cancelled for free within 24 hours.",
        "Here is your code: SPRING. Use it before 15 April 2027 and save.",
        "По вашей просьбе подписка отменена. Возвращайтесь в любое время.",
        "На ваше прохання підписку скасовано.",
        "Na vaši žádost bylo předplatné zrušeno.",
    ] {
        let mailbox = Mailbox::new(true);
        knows(&mailbox, SHOP);
        let placement = mailbox.deliver(&Letter::new(SHOP, hour(TODAY), "Information", text));
        assert!(!at_once_or_soon(&placement), "{text}: {placement:#?}");
        assert_ne!(placement.place, Place::NeedsMe, "{text}");
    }
}
