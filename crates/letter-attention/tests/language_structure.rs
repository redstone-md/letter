//! What the form of a mail says in any language, and what the short list for
//! the neighbouring languages may do.

mod language_support;

use language_support::{deadlines, local, plain, read};
use letter_attention::{Loss, TextFacts, What};
use letter_core::{BulkMarks, MessageContent};

fn losses(facts: &TextFacts) -> Vec<Loss> {
    let found = facts.findings.iter().filter(|found| found.counts);
    found
        .filter_map(|found| match found.what {
            What::Loss(loss) => Some(loss),
            _ => None,
        })
        .collect()
}

fn is_withdrawn(facts: &TextFacts) -> bool {
    let mut found = facts.findings.iter();
    found.any(|found| found.what == What::Withdrawn)
}

fn circular(subject: &str, text: &str) -> MessageContent {
    MessageContent {
        bulk: BulkMarks {
            list_id: Some("news.host.example".into()),
            ..BulkMarks::default()
        },
        ..plain(subject, text)
    }
}

#[test]
fn a_failed_job_is_a_loss_in_any_language() {
    for text in [
        "Етап: deploy\n\nERROR: Job failed: exit code 255",
        "FEHLER: Sicherung unvollständig",
        "md0 : active raid5 sdb1[1] sda1[0](F)\n 512k chunk [3/2] [_UU]",
        "sauvegarde: Permission denied\n/dev/sdb1 916G 916G 0 100% /mnt/backup",
    ] {
        assert_eq!(losses(&read(plain("web02", text))), [Loss::Fault], "{text}");
    }
}

#[test]
fn a_log_without_a_failure_is_no_loss() {
    for text in [
        "Packing /var/www ... ok\n0 errors, exit code 0",
        "md0 : active raid5 [3/3] [UUU]",
        "The guide explains what \"Permission denied\" means.",
    ] {
        assert!(losses(&read(plain("web02", text))).is_empty(), "{text}");
    }
}

#[test]
fn a_fault_that_is_over_opens_nothing_and_stays_in_sight() {
    let facts = read(plain("[Resolved] deploy", "Job failed: exit code 1"));
    assert!(losses(&facts).is_empty() && is_withdrawn(&facts));
}

#[test]
fn a_threat_in_quotation_marks_is_a_headline_only_in_a_circular() {
    let text = "Many of you wrote to us about this text: “Your account has been suspended today”.";
    let facts = read(circular("Stay safe", text));
    assert!(
        losses(&facts).is_empty() && is_withdrawn(&facts),
        "{facts:?}"
    );
    assert_eq!(losses(&read(plain("Look", text))), [Loss::Suspended]);
}

#[test]
fn a_debt_of_zero_is_no_debt() {
    let of = |amount: &str| {
        losses(&read(plain(
            "Выписка",
            &format!("Просроченная задолженность: {amount}\u{a0}₽\n\nСпасибо."),
        )))
    };
    assert!(of("0,00").is_empty());
    assert!(!of("0,50").is_empty() && !of("300,00").is_empty());
}

#[test]
fn the_time_of_a_log_line_is_no_day() {
    let text = "Ключ доступа просрочен.\n[03:04:41] ошибка: ключ просрочен";
    assert!(deadlines(&read(plain("backup", text))).is_empty());
}

#[test]
fn neighbouring_languages_name_the_last_day() {
    for (text, day) in [
        (
            "Bitte überweisen Sie 84,00 EUR bis spätestens Freitag, den 8. Januar 2027.",
            "2027-01-08T23:59",
        ),
        (
            "Prosimy o podpisanie umowy najpóźniej do 7 stycznia 2027 r.",
            "2027-01-07T23:59",
        ),
        (
            "Vă rugăm să achitați suma până la 5 ianuarie 2027.",
            "2027-01-05T23:59",
        ),
        (
            "Kérjük, legkésőbb 2027. január 12-ig rendezze a hátralékot.",
            "2027-01-12T23:59",
        ),
    ] {
        let facts = read(plain("Rechnung", text));
        let days: Vec<_> = deadlines(&facts).iter().map(|found| found.at).collect();
        assert_eq!(days, [Some(local(day))], "{text}");
        assert_eq!(facts.language, None, "such mail never becomes ordinary");
    }
}

#[test]
fn neighbouring_languages_say_that_nothing_is_needed() {
    for text in [
        "Wir bestätigen Ihre Kündigung. Ihr Vertrag endet am 31.01.2027. Sie müssen nichts weiter tun.",
        "Der Zugang zum Webmail kann am 12. Januar 2027 kurz unterbrochen sein.",
        "Sie können die Ware bis zum 30.01.2027 kostenlos zurücksenden.",
        "Befizetését megkaptuk, köszönjük. Tartozása nincs.",
        "Nu aveți restanțe. Următoarea factură va fi emisă pe 15 ianuarie 2027.",
    ] {
        let facts = read(plain("Info", text));
        assert!(
            losses(&facts).is_empty() && deadlines(&facts).is_empty(),
            "{text}: {facts:?}"
        );
    }
}
