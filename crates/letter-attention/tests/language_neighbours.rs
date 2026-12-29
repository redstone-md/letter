//! Several languages in one mail, and words that mean one thing in a language
//! and another in its neighbour.

mod language_support;

use language_support::{deadlines, local, plain, read};
use letter_attention::{Finding, Loss, What};

fn counted(text: &str) -> Vec<Finding> {
    let findings = read(plain("Info", text)).findings.into_iter();
    findings.filter(|found| found.counts).collect()
}

fn days(text: &str) -> Vec<Option<chrono::DateTime<chrono::Utc>>> {
    let facts = read(plain("Info", text));
    deadlines(&facts).iter().map(|found| found.at).collect()
}

#[test]
fn a_foreign_sentence_is_read_beside_a_related_language() {
    for text in [
        "Здравствуйте, спасибо за разговор сегодня утром. Мы встречаемся в офисе, как обычно, до \
         встречи. До петок ни недостига вашиот потпис.",
        "Dobrý den, děkuji za dnešní rozhovor. Poznámky jsou v příloze a sejdeme se jako obvykle \
         v kanceláři. Do petka nam manjka vaš podpis.",
    ] {
        let found = counted(text);
        let asks = |found: &Finding| matches!(found.what, What::Demand | What::Request);
        assert!(found.iter().any(asks), "{text}: {found:?}");
    }
}

#[test]
fn a_neighbour_asks_for_nothing_in_a_sentence_it_knows_less_of() {
    // "Poraď" is "advise me" in Slovak.
    let found = counted("Pořád si pouštíme to video, děkujeme za krásný den.");
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn an_unpaid_bill_is_no_bill_that_is_paid() {
    for (text, loss) in [
        (
            "Sehr geehrte Frau Weber, Ihre Rechnung 4711 ist trotz Mahnung nicht bezahlt.",
            Loss::Overdue,
        ),
        (
            "Wie gewünscht haben wir nichts unternommen, Ihr Konto ist gesperrt.",
            Loss::Suspended,
        ),
    ] {
        let found = counted(text);
        let is_loss = |found: &Finding| found.what == What::Loss(loss);
        assert!(found.iter().any(is_loss), "{text}: {found:?}");
    }
}

/// "Be" is "without" in Lithuanian, and "do" makes a price in Galician.
#[test]
fn a_word_of_one_language_takes_nothing_back_in_a_sentence_of_another() {
    let threat = "Your server will be suspended on 5 January 2027.";
    let found = counted(&format!(
        "Jūsų serveris yra be apsaugos ir be kopijų, jis yra senas.\n\n{threat}"
    ));
    let is_loss = |found: &Finding| found.what == What::Loss(Loss::Suspended);
    assert!(found.iter().any(is_loss), "{found:?}");

    let week = "Prosím pošlete podklady do týdne.";
    let beside = "Grazas, ata logo, o contrato non está listo e a casa é nosa.";
    assert_eq!(days(&format!("{week}\n\n{beside}")), days(week));
    assert_eq!(days(week).len(), 1);
}

#[test]
fn half_hours_are_read_as_each_language_counts_them() {
    let half_past_four = Some(local("2026-12-29T16:30"));
    for text in [
        "Bitte senden Sie uns die Unterlagen morgen bis halb fünf zurück.",
        "Pošlete nám prosím podepsanou smlouvu zítra do půl páté.",
        "Merci de nous envoyer le contrat signé demain avant quatre heures et demie.",
        "Please send us the signed contract tomorrow by half past four.",
    ] {
        assert_eq!(days(text), [half_past_four], "{text}");
    }
}

#[test]
fn a_day_in_the_past_is_no_deadline() {
    for text in [
        "Bitte prüfen Sie den Server, seit heute früh ist er nicht erreichbar.",
        "Merci de vérifier le serveur, il est inaccessible depuis ce matin.",
        "Please check the server, it has been down since this morning.",
        "Zkontrolujte prosím server, od rána je nedostupný.",
    ] {
        assert_eq!(days(text), [], "{text}");
    }
}
