//! Words of a demand or a loss that tell of everyday things, and the same words
//! where they mean it.

mod language_support;

use language_support::{deadlines, plain, read};
use letter_attention::{TextFacts, What};

fn finds(facts: &TextFacts, is: fn(&What) -> bool) -> bool {
    let mut found = facts.findings.iter().filter(|found| found.counts);
    found.any(|found| is(&found.what))
}

fn loses(text: &str) -> bool {
    finds(&read(plain("Info", text)), |what| {
        matches!(what, What::Loss(_))
    })
}

#[test]
fn a_program_that_tidies_up_after_itself_reports_no_loss() {
    for text in [
        "The nightly job is done, 412 old log files were deleted.",
        "Der Lauf ist fertig, 412 alte Dateien wurden gelöscht.",
        "Le nettoyage est terminé, 412 anciens fichiers ont été supprimés.",
        "Ночной запуск завершён, удалено 412 файлов.",
    ] {
        let facts = read(plain("Info", text));
        assert!(!loses(text), "{text}: {facts:#?}");
        let was_taken_back = |what: &What| matches!(what, What::Withdrawn);
        assert!(finds(&facts, was_taken_back), "it stays in sight: {text}");
    }
    for text in [
        "Your account was deleted.",
        "Your 412 files were deleted.",
        "4 snapshots will be deleted. Download them before 10 January.",
        "The servers db-2 and mail-1 were shut down.",
        "Das Archiv 2025 wurde gelöscht.",
        "Ihr Konto wurde gelöscht.",
        "Ваш аккаунт удалён.",
    ] {
        assert!(loses(text), "{text}");
    }
}

#[test]
fn to_expect_something_is_nothing_to_do() {
    for text in [
        "Ремонтную бригаду ожидайте 5 января.",
        "Čekejte náš telefonát 5. ledna.",
        "Майстра чекайте 5 січня.",
        "Kuriera spodziewaj się 5 stycznia.",
    ] {
        let facts = read(plain("Info", text));
        let is_free = deadlines(&facts).is_empty();
        assert!(is_free, "{text}: {facts:#?}");
    }
    let facts = read(plain("Info", "Оплатите счёт до 5 января."));
    assert_eq!(deadlines(&facts).len(), 1, "{facts:#?}");
}

/// The endings of a French command and of a verb in the present are the same.
#[test]
fn a_french_verb_with_its_subject_is_no_request() {
    let asks = |text| finds(&read(plain("Info", text)), |what| *what == What::Request);
    assert!(!asks("Elle envoie des photos de la plage."));
    assert!(!asks("J'ai signé la carte de Paul."));
    assert!(asks("Envoie les papiers à Paul."));
}
