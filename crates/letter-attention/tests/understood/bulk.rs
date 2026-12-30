//! News about courts, bridges and fraudsters.

use letter_attention::{Act, Place, Target, UnclearGroup};

use crate::{
    TODAY, assert_silent, at_once_or_soon, knows,
    letters::Letter,
    newsletter,
    world::{Mailbox, hour},
};

const FROM: &str = "news@daily-tech.example";

const ABOUT_THE_WORLD: [&str; 16] = [
    "A court ordered the phone maker to open its shop to rivals.",
    "Accounts that violate our terms may be suspended. Nothing changes for you.",
    "We may be required by law enforcement to share data.",
    "Our store in Prague will be closed on 15 April.",
    "The bridge will be closed on 15 April.",
    "Cheaters have been banned.",
    "Expired tokens are now removed.",
    "In the last episode a lawyer is summoned before the court.",
    "Debt collection manager wanted in Brno, full time.",
    "Fraudsters say that your account will be blocked. Do not believe them.",
    "Суд обязал компанию открыть магазин приложений для конкурентов.",
    "Мошенники говорят, что ваш счёт будет заблокирован. Не верьте им.",
    "Суд зобов'язав компанію відкрити крамницю застосунків для конкурентів.",
    "Soud nařídil firmě otevřít obchod s aplikacemi konkurenci.",
    "New sandals are here. All rights reserved. Any copyright infringement will be prosecuted.",
    "Legal: consumers may take disputes to the court. Copyright holder: Shoes.",
];

#[test]
fn news_about_the_world_rings_nobody_when_the_newsletter_is_known() {
    let mailbox = Mailbox::new(true);
    knows(&mailbox, FROM);
    for (at, text) in (TODAY..).zip(ABOUT_THE_WORLD) {
        let placement = mailbox.deliver(&newsletter(FROM, at, "This week", text));
        assert_silent(&placement, text);
    }
}

/// A loss that concerns the reader still counts in a mass mail.
#[test]
fn a_loss_of_the_readers_own_service_counts_in_a_known_newsletter() {
    for text in [
        "Your account will be deleted on 20 February 2027.",
        "The network of web-1 will be shut down on 20 February 2027.",
        "Ваш аккаунт будет удалён 20 февраля 2027 года.",
    ] {
        let mailbox = Mailbox::new(true);
        knows(&mailbox, FROM);
        let placement = mailbox.deliver(&newsletter(FROM, TODAY, "This week", text));
        assert_eq!(placement.place, Place::NeedsMe, "{text}: {placement:#?}");
        assert!(at_once_or_soon(&placement), "{text}");
    }
}

/// The marks of a newsletter say nothing about a court or a debt.
#[test]
fn a_provider_that_names_something_of_the_reader_is_heard() {
    let desk = "billing@host-nord.example";
    for (subject, text) in [
        (
            "Final notice: domain me.example is unpaid",
            "Details are in the panel.",
        ),
        (
            "Court order concerning me.example",
            "A court ordered the domain to be blocked.",
        ),
        (
            "Legal notice about nw-14",
            "A lawsuit was filed about contents on nw-14.",
        ),
        (
            "Subpoena received",
            "The police asked the provider for data of customer 40718.",
        ),
        (
            "Суд по домену me.example",
            "Суд обязал заблокировать домен.",
        ),
        (
            "Суд щодо домену me.example",
            "Суд зобов'язав заблокувати домен.",
        ),
        (
            "Soudní rozhodnutí k doméně me.example",
            "Soud nařídil blokaci domény.",
        ),
        (
            "Exekuce",
            "Soud nařídil exekuci na majetek zákazníka 40718.",
        ),
    ] {
        let mailbox = Mailbox::new(true);
        knows(&mailbox, desk);
        let notice = "The firewall of your server web-1 was restarted.";
        mailbox.deliver(&Letter::new(desk, hour(TODAY - 2), "Firewall", notice));
        let placement = mailbox.deliver(&newsletter(desk, TODAY, subject, text));
        assert_eq!(placement.place, Place::NeedsMe, "{subject}: {placement:#?}");
        assert!(at_once_or_soon(&placement), "{subject}");
    }
}

/// Aircraft, viruses, shops and fines have names and numbers as well.
#[test]
fn news_that_names_the_things_of_others_rings_nobody() {
    let mailbox = Mailbox::new(true);
    knows(&mailbox, FROM);
    let texts = [
        "A court fined the maker 40718 euros.",
        "The court ordered lamp-shop.example to pay.",
        "A lawsuit was filed about the crash of an A-320.",
        "Суд оштрафовал компанию на 50000 рублей.",
    ];
    for (at, text) in (TODAY..).zip(texts) {
        let placement = mailbox.deliver(&newsletter(FROM, at, "Court ruling", text));
        assert_silent(&placement, text);
    }
}

/// A bill that carries an unsubscribe header is a bill.
#[test]
fn a_known_sender_of_bills_may_mark_them_as_mass_mail() {
    let mailbox = Mailbox::new(true);
    knows(&mailbox, FROM);
    let text = "The amount of 1200 CZK is due by 20 February 2027.";
    let placement = mailbox.deliver(&newsletter(FROM, TODAY, "Invoice 118", text));
    assert_eq!(placement.place, Place::NeedsMe, "{placement:#?}");
}

#[test]
fn a_decision_about_the_sender_calms_a_newsletter_and_keeps_own_servers_loud() {
    let targets = [
        Target::Sender(FROM.into()),
        Target::Domain("daily-tech.example".into()),
    ];
    for act in [Act::Spam, Act::StayVisible] {
        for target in &targets {
            let mailbox = Mailbox::new(true);
            knows(&mailbox, FROM);
            mailbox.decide(hour(TODAY - 1), act, target.clone());
            for (at, text) in (TODAY..).zip([
                ABOUT_THE_WORLD[0],
                "Your subscription will be cancelled on 20 February 2027.",
            ]) {
                let placement = mailbox.deliver(&newsletter(FROM, at, "This week", text));
                assert_silent(&placement, text);
            }
            let text = "The network of web-1 will be shut down on 20 February 2027.";
            let mine = mailbox.deliver(&newsletter(FROM, TODAY + 9, "This week", text));
            assert!(at_once_or_soon(&mine), "{act:?} {target:?}: {mine:#?}");
        }
    }
}

#[test]
fn urgent_words_without_a_reader_share_one_line() {
    let mailbox = Mailbox::new(true);
    knows(&mailbox, FROM);
    let letter = newsletter(FROM, TODAY, "This week", ABOUT_THE_WORLD[4]);
    let group = mailbox.deliver(&letter).group;
    assert_eq!(group, Some(UnclearGroup::UrgentBulk));
}
