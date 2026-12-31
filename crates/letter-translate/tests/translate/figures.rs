//! Sums, days and times. The answers with marks are those of the real models.

use std::time::{Duration, Instant};

use crate::paragraphs::{translate_from, words};

#[tokio::test]
async fn a_sum_and_a_day_arrive_as_they_were_meant() {
    for (from, text, heard, answer, expected) in [
        (
            "de",
            "Der Kaufpreis beträgt 12.500 EUR.",
            "Der Kaufpreis beträgt X1.",
            "Покупная цена - X1.",
            "Покупная цена - 12\u{a0}500 EUR.",
        ),
        (
            "de",
            "Der Preis beträgt 25,00 € pro Monat.",
            "Der Preis beträgt X1 pro Monat.",
            "Цена - X1 в месяц.",
            "Цена - 25,00 € в месяц.",
        ),
        (
            "de",
            "Die Wohnung kostet 1.850 Euro und hat 65 Quadratmeter.",
            "Die Wohnung kostet X1 Euro und hat 65 Quadratmeter.",
            "Квартира стоит X1 Евро и имеет 65 квадратных метров.",
            "Квартира стоит 1\u{a0}850 Евро и имеет 65 квадратных метров.",
        ),
        (
            "de",
            "Bitte überweisen Sie 1.250,50 € bis zum 15.01.2027 auf unser Konto.",
            "Bitte überweisen Sie X1 bis zum X2 auf unser Konto.",
            // The second mark has a Cyrillic letter.
            "Пожалуйста, переведите X1 на наш счет до Х2.",
            "Пожалуйста, переведите 1\u{a0}250,50 € на наш счет до 15.01.2027.",
        ),
        (
            "de",
            "Ihr Paket kommt in 3 Tagen an.",
            "Ihr Paket kommt in 3 Tagen an.",
            "Ваш пакет прибывает через 3 дня.",
            "Ваш пакет прибывает через 3 дня.",
        ),
        (
            "cs",
            "Faktura na 1 250,00 Kč je splatná 13. 1. 2027.",
            "Faktura na X1 je splatná X2.",
            "Счет за X1 оплачивается X2.",
            "Счет за 1\u{a0}250,00 Kč оплачивается 13. 1. 2027.",
        ),
        (
            "cs",
            "Sleva 20 % platí do 31. 12. 2026 23:59.",
            "Sleva 20 % platí do X1.",
            "Скидка 20% составляет до X1.",
            "Скидка 20% составляет до 31. 12. 2026 23:59.",
        ),
        (
            "en",
            "Your payment of $1,299.95 is due at 5 p.m.",
            "Your payment of X1 is due at 5 p.m.",
            "Ваша оплата X1 должна быть произведена в 17:00.",
            "Ваша оплата $1\u{a0}299,95 должна быть произведена в 17:00.",
        ),
    ] {
        let (translated, asked) = translate_from(from, words(text), |_| answer.to_owned()).await;
        assert_eq!(asked, [heard]);
        assert_eq!(translated.text, expected);
        assert_eq!(translated.kept, 0);
    }
}

#[tokio::test]
async fn a_wrong_or_exchanged_figure_is_not_shown() {
    for (text, answer) in [
        ("Preis 12,50 € heute", "Price €1250 today"),
        ("Preis 1,5 Mio heute", "Price 15 Mio today"),
        ("Am 3.4. um 5 Uhr", "On 4/5 at 3"),
        (
            "Karel dostane 500 a Jana 300.",
            "Карел получает 300 и Яна 500.",
        ),
        (
            "Karel dostane 500 Kč a Jana 300 Kč.",
            "Карел получает X2 и Яна X1.",
        ),
        ("Zbývá 5 dní.", "Осталось 5 дней, X7."),
    ] {
        let (translated, _) = translate_from("de", words(text), |_| answer.to_owned()).await;
        assert_eq!(translated.text, text);
        assert_eq!(translated.kept, 1);
    }
}

/// A sender chooses how long a paragraph is, and nobody waits for one that is
/// not wanted any more.
#[tokio::test]
async fn an_endless_paragraph_takes_no_endless_time_and_can_be_given_up() {
    let started = Instant::now();
    for piece in ["Go a@b.cc now. ", "12345. ", "12345 "] {
        let text = piece.repeat(300_000 / piece.len());
        translate_from("en", words(&text), str::to_owned).await;
    }
    assert!(
        started.elapsed() < Duration::from_secs(60),
        "{:?}",
        started.elapsed()
    );

    let text = "12345. ".repeat(40_000);
    let work = tokio::spawn(async move {
        translate_from("en", words(&text), str::to_owned).await;
    });
    tokio::task::yield_now().await;
    work.abort();
    assert!(work.await.is_err_and(|error| error.is_cancelled()));
}
