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
