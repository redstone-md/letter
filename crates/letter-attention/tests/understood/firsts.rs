//! What a known organisation writes for the first time.

use letter_attention::{Place, UnclearGroup};

use crate::{
    TODAY, knows,
    letters::Letter,
    world::{Mailbox, hour},
};

const FORGE: &str = "noreply@forge.example";

fn deliver(subject: &str, text: &str, times: i64) -> letter_attention::Placement {
    let mailbox = Mailbox::new(true);
    knows(&mailbox, FORGE);
    let deliver = |number| {
        let letter = Letter::new(FORGE, hour(TODAY + number), subject, text);
        mailbox.deliver(&letter)
    };
    for number in 1..times {
        deliver(number);
    }
    deliver(times)
}

/// Seen in a first hour: the first text went to Quiet as "asks for nothing".
#[test]
fn a_warning_about_a_leaked_key_stands_alone_and_in_sight() {
    for (subject, text) in [
        (
            "Heads up: deploy/.env is on the internet",
            "A token that opens your production panel sits in shop/panel for everybody to read. \
             Swap the token for a new one.",
        ),
        (
            "Безопасность",
            "В открытом репозитории shop/panel найден ваш токен. Его может прочитать кто угодно.",
        ),
        (
            "Безпека",
            "Ваш пароль до панелі потрапив у відкритий репозиторій, його може прочитати будь-хто. \
             Замініть пароль.",
        ),
        (
            "Upozornění",
            "Ve veřejném repozitáři shop/panel jsme našli přístupový klíč. Kdokoli si ho může \
             přečíst. Vyměňte klíč.",
        ),
    ] {
        for times in [1, 2] {
            let placement = deliver(subject, text, times);
            assert_ne!(placement.place, Place::Ordinary, "{text}");
            let is_folded = matches!(placement.group, Some(UnclearGroup::FirstSeen(_)));
            assert!(!is_folded, "{text}");
        }
    }
}

/// A partial pack has no words for a leak and none for missing goods. Such mail
/// must not leave the sight of the user for that.
#[test]
fn a_leak_and_missing_goods_stay_in_sight_without_words_for_them() {
    for (subject, text) in [
        (
            "Hinweis",
            "In einem öffentlichen Verzeichnis haben wir Ihren Zugangsschlüssel gefunden. Jeder \
             kann ihn dort lesen.",
        ),
        (
            "Informacja",
            "W publicznym repozytorium znaleźliśmy Twój klucz dostępu. Każdy może go tam \
             przeczytać.",
        ),
        (
            "Votre commande",
            "Le livreur vient de déposer votre commande. Il manque quelque chose ? Écrivez-nous.",
        ),
    ] {
        for times in [1, 2] {
            let placement = deliver(subject, text, times);
            let is_seen = matches!(placement.place, Place::Unclear | Place::NeedsMe);
            assert!(is_seen, "{text}: {placement:#?}");
        }
    }
}

#[test]
fn a_new_plain_text_is_shown_once_and_folded() {
    let (subject, text) = (
        "A word from the forge",
        "The house has a new roof, and the birds are back under it.",
    );
    let first = deliver(subject, text, 1);
    assert_eq!(first.place, Place::Unclear);
    assert!(matches!(first.group, Some(UnclearGroup::FirstSeen(_))));
    let again = deliver(subject, text, 2);
    assert_eq!(again.place, Place::Ordinary, "{:?}", again.reasons);
}

#[test]
fn a_ban_by_an_own_guard_is_no_loss() {
    let guard = "Hi,\n\nThe IP 198.51.100.219 has just been banned by Fail2Ban after 6 attempts \
                 against sshd on web-7.\n\nRegards,\nFail2Ban";
    let subject = "[Fail2Ban] sshd: banned 198.51.100.219 from web-7";
    let placement = deliver(subject, guard, 1);
    let is_loss = |it: &letter_attention::Reason| it.rule == letter_attention::Rule::Loss;
    assert!(
        !placement.reasons.iter().any(is_loss),
        "{:?}",
        placement.reasons
    );
}
