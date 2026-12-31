//! Codes and links that Letter offers as a button. A wrong one is worse than
//! none, so mail with other numbers counts as much as mail with a code.

use letter_attention::{
    OneTimeCode, Party, Proof, Relation, SenderFacts, Standing, confirming_link, one_time_code,
};
use letter_core::{Alternative, AlternativeKind, Link, MessageContent};

fn copied(text: &str) -> Option<String> {
    one_time_code(text).as_ref().map(OneTimeCode::copied)
}

#[test]
fn a_code_is_found_however_it_is_written() {
    let mut wrong = Vec::new();
    for (text, code) in [
        ("Your verification code is 482913.", "482913"),
        ("Your verification code is G-482913.", "482913"),
        ("G-482913 is your verification code.", "482913"),
        ("Your sign-in code: 123-456", "123456"),
        ("Your security code: 4829 1345", "48291345"),
        ("Your OTP is 48 29 13", "482913"),
        ("Enter this code to sign in:\n\n482913", "482913"),
        (
            "Use the following code to finish signing in\n\nG-482913",
            "482913",
        ),
        (
            "Here is the login code you requested:\n\n5F3KP\n\nIt ends soon.",
            "5F3KP",
        ),
        (
            "Enter this code to verify your device:\n\nABCD-EFGH",
            "ABCD-EFGH",
        ),
        ("Your verification code is AB12-9XK4.", "AB12-9XK4"),
        ("Your sign-in code:\n\nXKQPLM\n\nThank you.", "XKQPLM"),
        (
            "Verify your email\n\n482913\n\nNever tell anybody this code.",
            "482913",
        ),
        ("Confirm the payment with code 482913", "482913"),
        ("Код активации: 482913", "482913"),
        ("Введите код 482913, чтобы войти.", "482913"),
        (
            "Чтобы войти, введите этот код:\n\n482 913\n\nОн действует 10 минут.",
            "482913",
        ),
        ("Введіть код 482913, щоб увійти.", "482913"),
        (
            "Pro přihlášení zadejte tento kód:\n\n482913\n\nPlatí 10 minut.",
            "482913",
        ),
        (
            "Zum Anmelden diesen Code eingeben:\n\n482913\n\nEr gilt 10 Minuten.",
            "482913",
        ),
        ("Your code: 482913. Do not share it.", "482913"),
        (
            "Your Example Account code is: 482913. Don't share it with anyone.",
            "482913",
        ),
        (
            "Your verification code for Example Shop is 482913.",
            "482913",
        ),
        (
            "Your verification code for Example Shop\n\n482913\n\nThank you.",
            "482913",
        ),
        ("The security code for card 4829 is 739201.", "739201"),
        ("Код подтверждения номера телефона: 482913", "482913"),
        ("Ihr Bestätigungscode lautet: 482913", "482913"),
        ("Twój kod weryfikacyjny to 482913.", "482913"),
        // The same one in the subject and in the text.
        (
            "482913 is your sign-in code\nYour sign-in code is 482 913.",
            "482913",
        ),
    ] {
        let found = copied(text);
        if found.as_deref() != Some(code) {
            wrong.push((text, found));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn other_numbers_are_no_codes() {
    let mut wrong = Vec::new();
    for text in [
        "Your order 482913 is confirmed. Sign in to see it.",
        "Order confirmation\n\n482913\n\nSign in to follow your order.",
        "Invoice 2026-4829 of 30.12.2026, 1 482 913 CZK. Confirm the payment by Friday.",
        "Invoice number:\n48291345\nVerify the amount before you pay.",
        "Call us to confirm: +420 482 913 555",
        "To verify your account call 800 482 913.",
        "Our postal code is 482913. Confirm your address.",
        "Zip code\n\n48291\n\nPlease confirm your address.",
        "Почтовый индекс 482913. Подтвердите адрес доставки.",
        "Код товара 482913, подтвердите заказ.",
        "PSČ 482 91, potvrďte adresu.",
        "Your customer number is 482913. Sign in with it.",
        "The season 2025-2026 begins. Confirm your place, dress code: casual.",
        "The access code of the year 2024-2025 was changed.",
        "Use the promo code SAVE20 when you sign in.",
        "Your code: SAVE20",
        "Early access code SPRING25: 25 % off after you sign in.",
        "Your access code gives you 20% off:\n\nSUMMER26",
        "Tracking code\n\nRR482913CZ\n\nSign in to follow the parcel.",
        "Error code 482913. Sign in again.",
        "The parcel waits in locker 7.\nVerify yourself with this code:\n\n482913",
        "Your verification code is ready. Reference 482913-77/2026.",
        "Your verification code costs 4829 CZK.",
        "Your sign-in code is 482913. Your other sign-in code is 739201.",
        "Use code WINTER26 to confirm your seat.",
        "Confirm your place with this code:\n\nWINTER26",
        "Booking code: 5F3KPQ. Log in to manage it.",
        "Your reservation code is 482913. Log in to manage your booking.",
        "Код бронирования: 482913. Войдите, чтобы управлять поездкой.",
        "Код клиента 482913, подтвердите данные.",
        "Kód rezervace 482913, přihlaste se do aplikace.",
        "SWIFT code\n\nABCDEF12\n\nConfirm the payment in your bank.",
        "Country code 48291, confirm your number.",
        "Verify the total: item code 48291345, two pieces.",
        "CONFIRM YOUR ADDRESS TODAY",
        "Two people shall sign in with one code: HTTPS and OAUTH2 are explained below.",
    ] {
        if let Some(code) = copied(text) {
            wrong.push((text, code));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A mail that speaks of a code names its card, account or order as well.
#[test]
fn a_number_beside_a_code_is_not_the_code() {
    let mut wrong = Vec::new();
    for text in [
        "We sent the verification code to 4829.",
        "Your verification code was sent to 4829.",
        "Your verification code for account 482913 was sent by SMS.",
        "The login code for user 482913 has been changed.",
        "Код подтверждения отправлен на номер 4829.",
        "Код подтверждения отправлен на номер: 4829.",
        "Код подтверждения для карты 4829 отправлен в SMS.",
        "Код доступа к договору 482913 изменён.",
        "Ověřovací kód pro kartu 4829 jsme odeslali v SMS.",
        "Bezpečnostní kód karty 4829 zablokován.",
        "Ihr Sicherheitscode für die Karte 4829 wurde geändert.",
        "Ihr Bestätigungscode für Auftrag 482913 kommt per SMS.",
        // Codes of shops, members, houses and forms.
        "Ваш код: 482913. Покажите его на кассе, чтобы получить скидку.",
        "Код абонента 482913, подтвердите показания счётчика.",
        "Код плательщика: 482913. Подтвердите оплату.",
        "Код подразделения 482-913, подтвердите паспортные данные.",
        "Код ОКПО: 48291345. Подтвердите реквизиты.",
        "Код сертификата: 482913. Активируйте его до 1 марта.",
        "Код вакансии: 482913. Подтвердите участие.",
        "Kód zásilky 48291345. Potvrďte doručení.",
        "Kód poukazu: 482913. Aktivace do 1. března.",
        "Kód pojištěnce 48291345, potvrďte údaje.",
        "Variabilní kód 482913, potvrďte platbu.",
        "Váš kód: 482913. Ukažte jej u pokladny.",
        "Ihr Code: 482913. Zeigen Sie ihn an der Kasse.",
        "Der Zugangscode zum Gebäude lautet 482913.",
        "Code der Filiale 48291, bitte bestätigen.",
        "Your access code for the door is 4829.",
        "Activate your gift card. Code: 48291345",
        "Verify your account by calling us. Code: 800-482",
        "Confirm your visit. Code of conduct 482913",
        "Your Example Club code is: 482913",
        "Confirm your booking\n\n48291345\n\nShow this code at the reception.",
    ] {
        if let Some(code) = copied(text) {
            wrong.push((text, code));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_hostile_text_is_read_in_time() {
    let lines = "code: 482913\n\nAB12C\n".repeat(20_000);
    let started = std::time::Instant::now();
    assert!(copied(&lines).is_some());
    assert!(started.elapsed().as_secs() < 20);
}

fn sender(standing: Standing) -> SenderFacts {
    SenderFacts {
        party: Party::Person("noreply@mail.shop.example".into()),
        name: "Shop".into(),
        address: "noreply@mail.shop.example".into(),
        standing,
        proof: Proof::None,
        relation: Relation::New,
        is_forwarded_by_me: false,
        answers_go_elsewhere: false,
    }
}

fn mail(subject: &str, links: &[(&str, &str)]) -> MessageContent {
    let mut part = Alternative::whole(AlternativeKind::Html, "Welcome to the shop.");
    part.links = links
        .iter()
        .map(|(label, target)| Link {
            target: (*target).to_owned(),
            label: (*label).to_owned(),
        })
        .collect();
    MessageContent {
        subject: subject.into(),
        alternatives: vec![part],
        ..MessageContent::default()
    }
}

#[test]
fn only_a_certain_link_confirms_an_address() {
    let proven = sender(Standing::Proven);
    let page = "https://shop.example/confirm/1";
    let offered = |subject: &str, links: &[(&str, &str)]| {
        let content = mail(subject, links);
        confirming_link(&content, &proven).map(|link| link.target.clone())
    };
    for (subject, label) in [
        ("Welcome", "Confirm your email address"),
        ("Welcome", "Verify email →"),
        ("Verify your email", "Confirm"),
        ("Добро пожаловать", "Подтвердить адрес электронной почты"),
        ("Vítejte", "Potvrdit e-mail"),
    ] {
        assert_eq!(offered(subject, &[(label, page)]).as_deref(), Some(page));
    }
    // The page behind it may send the reader on, but only within the shop.
    let onward = "https://shop.example/confirm?next=https://www.shop.example/welcome";
    assert!(offered("Welcome", &[("Verify email", onward)]).is_some());
    for target in [
        "https://shop.example/go?to=https://evil.test/",
        "https://shop.example/go?to=//evil.test/",
        "https://shop.example/go?to=https:%5C%5Cevil.test/",
        "https://shop.example/go?to=https%253A%252F%252Fevil.test",
        "https://shop.example/go/https://evil.test/",
        "https://shop.example/go#https://evil.test/",
        "https://shop.example/go?a=https://shop.example/?b=https://evil.test/",
    ] {
        assert_eq!(
            offered("Welcome", &[("Verify email", target)]),
            None,
            "{target}"
        );
    }
    // The address may be the one that a parcel goes to.
    for (subject, label) in [
        ("Your order", "Confirm your address"),
        ("Confirm your address for the delivery", "Confirm"),
        ("Confirm your email for the delivery", "Confirm"),
        ("Подтвердите адрес доставки", "Подтвердить"),
        ("Potvrdit adresu doručení", "Potvrdit"),
    ] {
        assert_eq!(offered(subject, &[(label, page)]), None, "{subject}");
    }
    for (subject, links) in [
        ("Welcome", vec![("Confirm", page)]),
        ("Welcome", vec![("Confirm your order", page)]),
        (
            "Welcome",
            vec![("Verify email", "https://shop.evil.example.test/1")],
        ),
        (
            "Welcome",
            vec![("Verify email", "https://shop.example@evil.test/")],
        ),
        ("Welcome", vec![("Verify email", "http://shop.example/1")]),
        (
            "Welcome",
            vec![
                ("Verify email", page),
                ("Confirm email", "https://shop.example/other"),
            ],
        ),
    ] {
        assert_eq!(offered(subject, &links), None, "{links:?}");
    }
    let content = mail("Welcome", &[("Verify email", page)]);
    for standing in [Standing::NotConfirmed, Standing::Contradicted] {
        assert!(confirming_link(&content, &sender(standing)).is_none());
    }
    // Anybody may have an address there.
    let public = SenderFacts {
        address: "somebody@gmail.com".into(),
        ..sender(Standing::Proven)
    };
    let content = mail("Welcome", &[("Verify email", "https://gmail.com/1")]);
    assert!(confirming_link(&content, &public).is_none());
}
