//! Numbers that no word calls a code: the mail only asks to type them.

use letter_attention::{OneTimeCode, one_time_code};

fn copied(text: &str) -> Option<String> {
    one_time_code(text).as_ref().map(OneTimeCode::copied)
}

#[test]
fn a_number_to_type_for_an_account_is_a_code() {
    for (text, code) in [
        (
            "Confirm your e-mail\nJust key in 7306 on the page and your account is ready.",
            "7306",
        ),
        (
            "Neues Passwort\nBitte geben Sie im Fenster die Ziffern 58310729 ein, um Ihr Passwort zurückzusetzen.",
            "58310729",
        ),
        // The verb stands behind the number.
        (
            "Yeni şifre\nYeni şifre belirlemek için 58310729 rakamlarını açık olan sayfaya girin.",
            "58310729",
        ),
        (
            "Восстановление доступа\nПерепишите эти четыре цифры в приложение:\n\n4076\n\nПароль пока не изменился.",
            "4076",
        ),
    ] {
        assert_eq!(copied(text).as_deref(), Some(code), "{text}");
    }
}

#[test]
fn a_number_to_type_for_something_else_is_none() {
    for text in [
        "Your parcel is here\nType 6382 on the locker screen. Sign in to your account to follow it.",
        "Team call\nSign in with your account and enter 551802 in the app to join the meeting.",
        "New portal\nTo sign in to your account, enter your customer number 482913 on the page.",
        "Confirm the transfer\nSign in to your account and type 2500 as the amount in the field.",
        "Commande 40718835\nConnectez-vous à votre compte et saisissez 40718835 sur la page.",
        "Tax return\nSign in to your account and type 2026 in the search field.",
        // The number belongs to something, wherever that is said.
        "On its way\nOrder 40718835 left our warehouse. Sign in to your account and type 40718835 on the page.",
        "Ärende\nÄrende 58123904 är öppet. Logga in på ditt konto och skriv 58123904 på sidan.",
        "New account\nTo sign in, type 20417733 on the page and then the password you chose at the desk.",
        "Новый доступ\nЧтобы войти в аккаунт, введите 20417733 на странице, а затем пароль, выбранный в отделении.",
        "A treat for you\nLog in to your account and enter R7KM3Z in the box before Sunday.",
        "Password rules\nNever type 123456 on the page: it is a bad password for your account.",
    ] {
        assert_eq!(copied(text), None, "{text}");
    }
}

#[test]
fn a_code_with_letters_needs_no_more_than_one_of_digits() {
    for text in [
        "Passwort vergessen?\nWiederherstellungscode: R7KM3Z",
        "Inicio de sesión nuevo\nTu código es R7KM3Z. Introdúcelo en la aplicación.",
        "New sign-in to your account\nIf this was you, enter R7KM3Z in the app.",
    ] {
        assert_eq!(copied(text).as_deref(), Some("R7KM3Z"), "{text}");
    }
    let booking = "Réservation XR7L2D\nVotre code : XR7L2D. Connectez-vous à votre compte.";
    let voucher = "Welcome\nCreate your account and use the code AUTUMN24 in the app.";
    assert_eq!((copied(booking), copied(voucher)), (None, None));
}

#[test]
fn the_name_of_a_sender_hides_no_code() {
    let text = "Reset your password\nTo choose a new password for your Hotel Birch account, enter the code 593817.";
    assert_eq!(copied(text).as_deref(), Some("593817"));
}

#[test]
fn an_event_keeps_its_code_even_for_minutes() {
    for text in [
        "Your webinar starts tomorrow\nYour webinar code is 593817. Please sign in within 10 minutes of the start.",
        "Zkouška\nKód ke zkoušce je 593817. Platí 45 minut.",
        // English names the code, Italian the meeting.
        "Riunione di mercoledì\nPasscode riunione: 9352",
    ] {
        assert_eq!(copied(text), None, "{text}");
    }
}

#[test]
fn an_advertisement_below_hides_no_code_of_an_account() {
    let advertised =
        "Confirm your e-mail\nYour code: 640218\n\nA discount and free delivery await you.";
    let shown = "Your visit\nYour confirmation code: 640218\n\nShow it at the checkout.";
    assert_eq!(copied(advertised).as_deref(), Some("640218"));
    assert_eq!(copied(shown), None);
}

#[test]
fn only_a_headline_about_signing_in_leads_with_its_code() {
    let headline = "Sign in\n482913: code to sign in to your account";
    let ticket = "Build 4821 failed\n4821: code review requested. Log in to confirm or reject.";
    assert_eq!(copied(headline).as_deref(), Some("482913"));
    assert_eq!(copied(ticket), None);
}
