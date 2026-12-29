//! What shops, hosts and registrars send every week. It names dates and asks
//! for nothing.

use crate::{
    TODAY, assert_in_sight, knows,
    letters::Letter,
    newsletter,
    world::{Mailbox, hour},
};

/// Subject, text, and whether it carries the marks of a newsletter.
const ROUTINE: [(&str, &str, bool); 7] = [
    (
        "shop.example has been renewed",
        "Hello Roman,\n\nshop.example was renewed for one year. The new expiry date is \
         8 September 2027.\n\nCharged: EUR 11.19\nCard: Visa ending 0119\n\n\
         Automatic renewal stays on.",
        false,
    ),
    (
        "studio.example has been renewed",
        "The domain was renewed automatically for one year. We have charged 12.99 EUR to your \
         account balance.\n\nNew expiry date: 19 September 2027",
        false,
    ),
    (
        "Server auction: 254 GB RAM from EUR 31",
        "Dear Client,\n\nnew machines have arrived in our server auction. The price drops every \
         few\nhours until somebody takes it.\n\nEPYC 7443P, 254 GB RAM, from EUR 31 per month\n\
         No setup fee until 22 February 2027\n\nYou can turn off product news in your account.",
        true,
    ),
    (
        "Double crumbs until 22 February 2027",
        "You have 822 crumbs. They expire at the end of the month!\n\n\
         https://tablemate.example/brno\n\nTablemate. Unsubscribe.",
        false,
    ),
    (
        "Tankovací karty: přehled za týden 36",
        "Karta 01 (dodávka): 79 l nafty, 2 601 Kč\nKarta 02 (osobní): 30 l benzinu, 1 547 Kč\n\
         Souhrnná faktura bude vystavena k poslednímu dni měsíce a uhrazena inkasem.\n\n-- \n\
         Ztrátu karty hlaste ihned na 500 000 140.",
        false,
    ),
    (
        "Дайджест: Как мы потеряли базу и нашли её через год",
        "Привет!\n\nСамое обсуждаемое за неделю:\n\n- Как мы потеряли базу и нашли её через год\n\
         - Домашний сервер из старого ноутбука\n- Почему ваш сервер заблокируют, а вы не \
         узнаете\n\nКомментариев за неделю: 1064.\n\n-- \nВы получили это письмо, потому что \
         подписаны на дайджест. Отписаться",
        true,
    ),
    (
        "Webinar: Black Friday without tears",
        "Hi Michael,\n\nSave your seat, places are limited. We start on 22 February 2027 at \
         15:00.\n\nRead more: https://sendpigeon.example/blog/4546148a\n\nSendpigeon, email \
         marketing for small teams. Unsubscribe from product news.",
        true,
    ),
];

fn letter(from: &str, subject: &str, text: &str, is_bulk: bool) -> Letter {
    if is_bulk {
        newsletter(from, TODAY, subject, text)
    } else {
        Letter::new(from, hour(TODAY), subject, text)
    }
}

#[test]
fn routine_mail_of_a_known_sender_is_no_case() {
    let mut cases = Vec::new();
    for (subject, text, is_bulk) in ROUTINE {
        let mailbox = Mailbox::new(true);
        let from = "service@shop-nord.example";
        knows(&mailbox, from);
        let placement = mailbox.deliver(&letter(from, subject, text, is_bulk));
        if placement.place == letter_attention::Place::NeedsMe {
            cases.push(subject);
        }
    }
    assert!(cases.is_empty(), "{cases:#?}");
}

/// The same words with a demand or a threat still call.
#[test]
fn a_real_end_in_the_same_words_stays_in_sight() {
    for (subject, text) in [
        (
            "shop.example has not been renewed",
            "The renewal failed. shop.example expires on 22 February 2027.",
        ),
        (
            "Your crumbs and your account",
            "Your account will be deleted on 22 February 2027.",
        ),
        (
            "shop.example was renewed",
            "shop.example was renewed for one year. The payment was declined, please pay until \
             22 February 2027.",
        ),
    ] {
        let mailbox = Mailbox::new(true);
        let from = "service@shop-nord.example";
        knows(&mailbox, from);
        let placement = mailbox.deliver(&letter(from, subject, text, false));
        assert_in_sight(&placement, subject);
    }
}

/// Seen among the cases of a first hour: none of these wants anything.
const NO_CASES: [(&str, &str); 6] = [
    (
        "Děkujeme, nákup je u Vás",
        "Dobrý den,\n\nřidič právě předal Váš nákup. Účtenka: 1 531,99 Kč.\n\nChybělo něco? \
         Napište nám do 24 hodin.",
    ),
    (
        "Your groceries",
        "Your driver has just handed over your order. Receipt: 61.20 EUR.\n\nSomething missing? \
         Write to us within 24 hours.",
    ),
    (
        "Payment received, thank you",
        "We charged EUR 64.99 to your card for the studio plan.\nThe next payment is on \
         12 December 2027. Your new price applies as announced.\n\nDownload invoice VK-610404",
    ),
    (
        "Order 601195 has left our warehouse",
        "Your order 601195 shipped today. Delivery normally takes 3 to 5 working days.\n\nNo \
         signature is needed if someone is at the workshop.",
    ),
    (
        "Zrychlete svůj web: obrázky v pěti krocích",
        "V novém návodu ukazujeme, jak na to v administraci.\n\nTento měsíc navíc sleva 40 % na \
         tarif Profi. Platí do 5. 10. 2027.",
    ),
    (
        "Плановые работы 07.03.2027",
        "Пройдут плановые работы на сетевом оборудовании. Возможны перерывы связи до 11 минут.\n\n\
         Серверы выключать не нужно, от вас ничего не требуется.",
    ),
];

#[test]
fn receipts_and_notes_of_parcels_are_no_cases() {
    for (subject, text) in NO_CASES {
        let mailbox = Mailbox::new(true);
        knows(&mailbox, "info@market.example");
        let letter = Letter::new("info@market.example", hour(TODAY), subject, text);
        let placement = mailbox.deliver(&letter);
        assert_ne!(
            placement.place,
            letter_attention::Place::NeedsMe,
            "{text}: {placement:#?}"
        );
    }
}

/// The words that take a demand back must not reach further than it.
#[test]
fn a_real_demand_beside_such_words_stays_a_case() {
    for text in [
        "Something missing? Your account will be suspended unless you pay the invoice within 24 \
         hours.",
        "The attack on your server has ended, but your server stays suspended until you reply \
         within 24 hours.",
        "Faktura 5517 není uhrazena. Při neuhrazení do 24 hodin vaše služby vypneme.",
    ] {
        let mailbox = Mailbox::new(true);
        knows(&mailbox, "info@market.example");
        let letter = Letter::new("info@market.example", hour(TODAY), "Notice", text);
        let placement = mailbox.deliver(&letter);
        assert_eq!(
            placement.place,
            letter_attention::Place::NeedsMe,
            "{text}: {placement:#?}"
        );
    }
}
