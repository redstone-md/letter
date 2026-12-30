//! Words that take a warning back must not take back the wrong one, and a
//! person's mail must not pass for a machine's.

mod language_support;

use language_support::{corpus::labels, deadlines, plain, read};
use letter_attention::{AutomaticAnswer, TextFacts, What};

fn sent(submitted: Option<&str>, subject: &str, text: &str) -> TextFacts {
    let mut content = plain(subject, text);
    content.auto_submitted = submitted.map(str::to_owned);
    read(content)
}

#[test]
fn a_no_or_a_tip_beside_a_loss_does_not_hide_it() {
    for (text, loss) in [
        (
            "Your domain is no longer paid for and will be suspended.",
            "suspended",
        ),
        ("We received abuse reports related to your server.", "abuse"),
        (
            "Spam is strictly prohibited, your server has been suspended.",
            "suspended",
        ),
        (
            "When the invoice is not paid, the hosting will be blocked.",
            "suspended",
        ),
        (
            "Take steps to secure your server or it will be disconnected.",
            "suspended",
        ),
        (
            "Due to attacks from your server it has been suspended.",
            "suspended",
        ),
        ("Your shop has been suspended.", "suspended"),
        ("У нас нет оплаты, ваш долг составляет 500 руб.", "overdue"),
        ("Без оплаты последует блокировка сервера.", "suspended"),
        ("Без оплати буде блокування сервера.", "suspended"),
        ("Bez úhrady dojde k přerušení dodávky.", "suspended"),
        ("Server bude bez dalšího upozornění vypnut.", "suspended"),
        ("Ваш магазин заблокирован.", "suspended"),
        ("Ваш вхід заблоковано.", "suspended"),
    ] {
        let found = labels(&read(plain("Notice", text)));
        assert!(found.contains(loss), "{text}: {found:?}");
    }
}

#[test]
fn a_person_who_mentions_an_absence_is_no_machine() {
    for (subject, text) in [
        (
            "Re: Contract",
            "Sorry for the automatic reply last week. Please sign it by Friday.",
        ),
        (
            "Back from holiday",
            "Hi, can you send me the contract by Friday?",
        ),
        (
            "Return from Prague",
            "Please confirm the hotel until tomorrow.",
        ),
        (
            "Re: Out of office",
            "When you return, please pay invoice 118 by Friday.",
        ),
        (
            "Re: Refund",
            "I got your message. Please send me the IBAN by Friday so that I can process it.",
        ),
        (
            "Re: Договор",
            "Спасибо за письмо. Рассмотрим ваше предложение, но пришлите реквизиты до пятницы.",
        ),
    ] {
        let facts = sent(None, subject, text);
        assert_eq!(facts.automatic, None, "{subject}: {text}");
        assert!(!deadlines(&facts).is_empty(), "{subject}: {facts:?}");
    }
}

/// Tickets and reminders carry "auto-generated" as well.
#[test]
fn a_demand_of_a_machine_stays_a_demand() {
    let text = "We need your statement within 24 hours. The report came back from our upstream.";
    let facts = sent(Some("auto-generated"), "Statement needed", text);
    assert_eq!(facts.automatic, Some(AutomaticAnswer::Other));
    assert!(
        facts
            .findings
            .iter()
            .any(|found| found.what == What::Demand)
    );
    assert_eq!(deadlines(&facts).len(), 1);
    // A subject alone does not take a person's date away.
    let person = sent(None, "В отпуске", "Подпиши договор до пятницы.");
    assert_eq!(deadlines(&person).len(), 1);
}

/// A set phrase speaks for itself, not for the threat before the comma.
/// "I cannot come" stands on its own line and denies nothing in the next one.
#[test]
fn somebody_who_is_ill_still_needs_a_replacement() {
    for text in [
        "Hallo,\nich bin krank und schaffe es nicht\nwir brauchen bis Montag Ersatz\nLena",
        "Hallo, ich bin krank, wir brauchen bis Montag Ersatz und ich komme nicht. Lena",
        "Dobrý den,\njsem nemocná a nepřijdu\npotřebujeme do pondělí náhradu\nLena",
    ] {
        let facts = read(plain("Krank", text));
        assert_eq!(deadlines(&facts).len(), 1, "{text}");
        assert!(
            labels(&facts).contains("ask"),
            "{text}: {:?}",
            labels(&facts)
        );
    }
}

#[test]
fn a_set_phrase_hides_only_what_belongs_to_it() {
    let labels = |text: &str| labels(&read(plain("Your account", text)));
    let suspended = |text: &str| labels(text).contains("suspended");
    let threat = "Your account will be suspended on 5 January 2027";
    let confidential = "this message is confidential and intended for the recipient only";
    assert!(suspended(&format!("{threat}, {confidential}")));
    let asked = "As you asked us, we looked at it, and your account will be suspended.";
    assert!(suspended(asked));
    assert!(!labels("As you asked, your account has been closed.").contains("closed"));
}

#[test]
fn a_legal_footer_asks_for_nothing_at_once() {
    for footer in [
        "If you have received this message in error, please tell us at once and delete it.",
        "You are not the intended recipient? Tell us at once.",
        "Wenn Sie diese E-Mail irrtümlich erhalten haben, informieren Sie uns bitte sofort.",
        "Если вы получили это письмо по ошибке, немедленно сообщите нам и удалите его.",
    ] {
        let facts = read(plain(
            "Numbers",
            &format!("The numbers are ready.\n\n{footer}"),
        ));
        assert!(deadlines(&facts).is_empty(), "{footer}");
    }
}
