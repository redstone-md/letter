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
    for text in [
        "Reset your password\nTo choose a new password for your Hotel Birch account, enter the code 593817.",
        "Sign in\nYour code to sign in to Webex Meetings is 593817. It expires in 10 minutes.",
        "Sign in\nUse 593817 to sign in to Harbour Meeting Rooms. The code expires in 10 minutes.",
        "Код\nКод для входа в сервис «Урок онлайн»: 593817. Код действует 10 минут.",
        // A greeting names no meeting.
        "Код\nВаш код подтверждения:\n\n593817\n\nОн действует 10 минут. До встречи!",
    ] {
        assert_eq!(copied(text).as_deref(), Some("593817"), "{text}");
    }
}

#[test]
fn a_request_to_sign_in_is_no_record_of_a_number() {
    let asked = "Your account\nType 482913 to confirm your request to sign in.";
    let croatian = "Prijava\nZa dovršetak prijave upišite 482913. Kod vrijedi 10 minuta.";
    let polite = "Inicio de sesión en tu cuenta\nEstimado usuario: escriba 482913 en la página para iniciar sesión.";
    for text in [asked, croatian, polite] {
        assert_eq!(copied(text).as_deref(), Some("482913"), "{text}");
    }
    let numbered = "Your account\nYour request to sign in 482913 is open. Sign in to your account and type 482913 on the page.";
    assert_eq!(copied(numbered), None);
}

#[test]
fn an_event_keeps_its_code_even_for_minutes() {
    for text in [
        "Your webinar starts tomorrow\nYour webinar code is 593817. Please sign in within 10 minutes of the start.",
        "Zkouška\nKód ke zkoušce je 593817. Platí 45 minut.",
        "Maths\nYour sign-in code for the Maths Exam is 593817. It expires in 10 minutes.",
        // Every German noun has a capital.
        "Webinar\nIhr Bestätigungscode für das Webinar Steuern lautet 593817. Er ist 30 Minuten gültig.",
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
    assert_eq!(copied(advertised).as_deref(), Some("640218"));
    for voucher in [
        "Your visit\nYour confirmation code: 640218\n\nShow it at the checkout.",
        "Your account is ready\nYour code: 640218\n\nUse it at checkout for free delivery.",
        "Your account is ready\nYour code: 640218\n\nEnter it in the basket and get a discount.",
    ] {
        assert_eq!(copied(voucher), None, "{voucher}");
    }
}

#[test]
fn only_a_headline_about_signing_in_leads_with_its_code() {
    let headline = "Sign in\n482913: code to sign in to your account";
    let ticket = "Build 4821 failed\n4821: code review requested. Log in to confirm or reject.";
    assert_eq!(copied(headline).as_deref(), Some("482913"));
    assert_eq!(copied(ticket), None);
}

#[test]
fn a_number_of_a_user_is_no_code() {
    for text in [
        "Your login details\nYour account is ready. To sign in, enter 407188 on the login page. Your password arrives in a separate letter.",
        "Ihre Zugangsdaten\nIhr Konto ist bereit. Geben Sie 407188 auf der Anmeldeseite ein, um sich anzumelden. Ihr Passwort kommt mit der Post.",
        "Your login details\nYour account is ready.\n\nTo sign in, enter 40718835 on the login page. You will use it every time.",
    ] {
        assert_eq!(copied(text), None, "{text}");
    }
    let renewed =
        "New password\nTo choose a new password, copy the digits 58310729 to the open page.";
    assert_eq!(copied(renewed).as_deref(), Some("58310729"));
    // A warning to change the password belongs to nearly every mail about a new device.
    for warned in [
        "New device\nWas it you who signed in to your account? Then enter 239457 on the page. If not, change your password now.",
        "Novo aparelho na sua conta\nSe foi você, use 239457 para entrar na conta. Se não foi, troque sua senha agora.",
        "Nové zařízení ve tvém účtu\nPokud jsi to ty, pro přihlášení napiš 239457. Pokud ne, změň si heslo.",
    ] {
        assert_eq!(copied(warned).as_deref(), Some("239457"), "{warned}");
    }
    let brief = "Sign in\nTo sign in to your account, enter 482913 on the page. It expires in 10 minutes. We never ask for your password.";
    assert_eq!(copied(brief).as_deref(), Some("482913"));
}

#[test]
fn a_registration_for_a_stay_brings_no_code_to_sign_in() {
    let stay = "Your registration\nYour confirmation code: 730184\n\nWe look forward to welcoming you to our hotel.";
    assert_eq!(copied(stay), None);
}

#[test]
fn a_class_behind_a_verification_code_does_not_hide_it() {
    let class =
        "Your account\nYour verification code is 482913. Enter it to sign in to your class.";
    assert_eq!(copied(class).as_deref(), Some("482913"));
    for other in [
        "Codi del curs\nCodi del curs: 270318",
        "Parking\nZone code is 610512. Confirm the new plate in your account.",
    ] {
        assert_eq!(copied(other), None, "{other}");
    }
}
