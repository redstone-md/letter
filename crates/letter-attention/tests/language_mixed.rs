//! Mail in more than one language: a passage that no full pack understands
//! keeps the mail in sight, and each part is read by the packs of its own.

mod language_support;

use language_support::{deadlines, local, plain, read, sections};
use letter_attention::{Language, Loss, TextFacts, What};
use letter_core::SectionKind;

const ENGLISH: &str = "Hello, thank you for the call this morning. The notes are attached \
    and the next meeting takes place in our office as usual.";
const GERMAN: &str = "Guten Tag, vielen Dank für das Gespräch heute Morgen. Die Notizen \
    liegen bei, und das nächste Treffen findet wie immer in unserem Büro statt.";

fn has_loss(facts: &TextFacts) -> bool {
    let mut found = facts.findings.iter().filter(|found| found.counts);
    found.any(|found| matches!(found.what, What::Loss(_)))
}

#[test]
fn one_foreign_sentence_keeps_the_mail_in_sight() {
    assert_eq!(
        read(plain("Info", ENGLISH)).language,
        Some(Language::English)
    );
    for foreign in [
        "Votre compte sera bloqué demain.",
        "Uw account wordt geblokkeerd.",
        "Twoje konto zostanie zablokowane.",
        "Ο λογαριασμός σας θα κλείσει.",
        // As many Czech words as Croatian ones.
        "Do petka nam nedostaje vaš potpis.",
        // Without spaces a whole sentence is one word.
        "您的服务器将被暂停。",
    ] {
        for text in [
            format!("{ENGLISH} {foreign}"),
            format!("{ENGLISH}\n\n{foreign}"),
            format!("{GERMAN} {foreign} Mit freundlichen Grüßen"),
        ] {
            assert_eq!(read(plain("Info", &text)).language, None, "{text}");
        }
    }
}

#[test]
fn one_shared_word_does_not_hide_a_foreign_sentence() {
    // "in", "i", "a" and "him" are words of the language around it as well.
    for foreign in [
        "Nekdo je prerezal ključavnico na našem zabojniku in polovice diskov ni.",
        "Neko je presjekao katanac na našem kontejneru i pola diskova nema.",
        "De Chauffer steet virun ärer Paart a kee mécht him op.",
        "Vodič stojí pred vašou bránou a nikto mu neotvára.",
    ] {
        let text = format!("{ENGLISH}\n{foreign}\nCheers, Ben");
        assert_eq!(read(plain("Info", &text)).language, None, "{text}");
    }
}

#[test]
fn slovak_made_of_czech_words_is_not_taken_for_czech() {
    for text in [
        "Ahoj Janka, už hodinu nám kvapká voda cez strop v kuchyni, ide to z tvojho bytu. \
         Vedro je skoro plné.",
        "Ahoj, ležím s horúčkou a zajtrajšiu nočnú nezvládnem. Náhradu som nezohnal.",
    ] {
        assert_eq!(read(plain("Strop", text)).language, None, "{text}");
    }
    let czech = "Ahoj Jano, z tvého bytu nám už hodinu kape voda stropem do kuchyně, kýbl je \
        skoro plný.";
    assert_eq!(read(plain("Voda", czech)).language, Some(Language::Czech));
}

#[test]
fn a_foreign_subject_counts_over_a_short_answer() {
    assert_eq!(read(plain("Votre compte sera bloqué", "Ok")).language, None);
}

#[test]
fn a_foreign_passage_is_found_behind_many_paragraphs() {
    let text = format!(
        "{}Twoje konto zostanie zablokowane.",
        "All is well here.\n\n".repeat(250)
    );
    assert_eq!(read(plain("Info", &text)).language, None);
}

#[test]
fn accents_typed_as_signs_of_their_own_are_read() {
    let text =
        "Ihre Rechnung vom 1. Dezember ist u\u{308}berfa\u{308}llig. Bitte zah\u{ad}len Sie.";
    let facts = read(plain("Rechnung", text));
    assert_eq!(facts.language, None);
    assert!(has_loss(&facts));
}

#[test]
fn a_forwarded_mail_keeps_its_own_order_of_day_and_month() {
    let own = "Hallo, kannst du das bitte für mich erledigen? Vielen Dank und liebe Grüße.\n\n";
    let forwarded = "Please send us the signed form by 03/04/2027. Your account will be \
        closed if we do not hear from you.";
    let parts = [
        (SectionKind::Newest, own),
        (SectionKind::Forwarded, forwarded),
    ];
    let facts = read(sections("Formular", &parts));
    let days: Vec<_> = deadlines(&facts).iter().map(|found| found.at).collect();
    assert_eq!(days, [Some(local("2027-03-04T23:59"))]);
}

#[test]
fn a_word_for_by_is_no_weekday_of_another_language() {
    for text in [
        "Prosimy o podpisanie umowy najpóźniej do 7 stycznia 2027 r.",
        "Prosíme o podpis smlouvy nejpozději do 7. ledna 2027.",
    ] {
        let facts = read(plain("Rechnung", text));
        let days: Vec<_> = deadlines(&facts).iter().map(|found| found.at).collect();
        assert_eq!(days, [Some(local("2027-01-07T23:59"))], "{text}");
    }
}

#[test]
fn italian_mail_is_raised_but_never_called_ordinary() {
    let text = "Gentile cliente, la fattura n. 118 risulta scaduta. La preghiamo di versare \
        l'importo entro il 14 gennaio 2027.";
    let facts = read(plain("Sollecito di pagamento", text));
    let losses = facts
        .findings
        .iter()
        .any(|found| found.what == What::Loss(Loss::Overdue));
    let days: Vec<_> = deadlines(&facts).iter().map(|found| found.at).collect();
    assert!(losses);
    assert_eq!(days, [Some(local("2027-01-14T23:59"))]);
    assert_eq!(facts.language, None);
}
