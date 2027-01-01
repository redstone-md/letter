//! Dates and spans of specification 5.7, read in Prague.

mod language_support;

use chrono::{DateTime, Utc};
use chrono_tz::Europe::Prague;
use language_support::{RULES, deadlines, evidence, local, monday, plain};
use letter_attention::{Deadline, DeadlineBasis, LanguageRules};
use letter_core::Arrival;

/// The deadlines of one sentence that arrived at `arrival` and says that it
/// was written at `written`.
fn read_at(text: &str, arrival: Option<&str>, written: Option<&str>) -> Vec<Deadline> {
    let mut mail = evidence(plain("Notice", text));
    mail.content.written_at = written.map(local);
    mail.arrival = Arrival {
        at: arrival.map(local),
        ..mail.arrival
    };
    let facts = RULES.read(&mail, &[]);
    deadlines(&facts).into_iter().cloned().collect()
}

#[track_caller]
fn only(found: Vec<Deadline>) -> Deadline {
    let [deadline] = <[Deadline; 1]>::try_from(found).expect("exactly one deadline");
    deadline
}

/// Sent and received on Monday, 28 December 2026, at 10:00.
#[track_caller]
fn one(text: &str) -> Deadline {
    let now = Some("2026-12-28T10:00");
    only(read_at(text, now, now))
}

fn times(deadline: &Deadline) -> [Option<DateTime<Utc>>; 2] {
    [deadline.at, deadline.other_reading]
}

const WITHIN: &str = "Please answer within 24 hours or your server will be locked.";

#[test]
fn a_span_counts_from_the_writing_and_shows_the_delay() {
    let found = only(read_at(
        WITHIN,
        Some("2026-12-28T09:00"),
        Some("2026-12-28T02:00"),
    ));
    assert_eq!(found.at, Some(local("2026-12-29T02:00")));
    let basis = DeadlineBasis::Within {
        minutes: 24 * 60,
        from: local("2026-12-28T02:00"),
        arrived: Some(local("2026-12-28T09:00")),
    };
    assert_eq!(found.basis, basis);
    assert_eq!(found.quote.text, WITHIN);
    assert!(!found.is_uncertain);
}

#[test]
fn a_header_that_cannot_be_right_is_ignored() {
    let arrival = "2026-12-28T09:00";
    // More than three days old, and later than the arrival.
    for written in [Some("2026-12-24T09:00"), Some("2026-12-28T11:00"), None] {
        let found = only(read_at(WITHIN, Some(arrival), written));
        assert_eq!(found.at, Some(local("2026-12-29T09:00")), "{written:?}");
        assert!(matches!(
            found.basis,
            DeadlineBasis::Within { arrived: None, .. }
        ));
    }
}

#[test]
fn without_an_arrival_no_date_is_invented() {
    for written in [Some("2026-12-28T02:00"), None] {
        let found = only(read_at(WITHIN, None, written));
        assert_eq!(times(&found), [None, None]);
        assert!(found.is_uncertain);
        assert_eq!(found.quote.text, WITHIN);
    }
    let dated = only(read_at("Pay by 15 January 2027.", None, None));
    assert_eq!(dated.at, Some(local("2027-01-15T23:59")));
}

#[test]
fn an_absurd_arrival_counts_as_unknown() {
    for at in [DateTime::<Utc>::MAX_UTC, DateTime::<Utc>::MIN_UTC] {
        for text in [WITHIN, "Pay by Friday.", "Pay by 5 January.", "Pay today."] {
            let mut mail = evidence(plain("Notice", text));
            mail.arrival.at = Some(at);
            let facts = RULES.read(&mail, &[]);
            let found = deadlines(&facts);
            assert_eq!((found[0].at, found[0].is_uncertain), (None, true), "{text}");
        }
    }
}

#[test]
fn an_uncertain_arrival_is_passed_on() {
    let mut mail = evidence(plain("Notice", WITHIN));
    mail.arrival.is_uncertain = true;
    let facts = RULES.read(&mail, &[]);
    assert!(deadlines(&facts)[0].is_uncertain);
}

#[test]
fn what_ends_on_a_day_ends_when_it_begins() {
    for text in [
        "Your contract ends on 15 January.",
        "Срок действия домена заканчивается 15 января.",
        "Термін дії домену закінчується 15 січня.",
        "Platnost vaší domény končí 15. ledna.",
    ] {
        let found = one(text);
        assert_eq!(found.at, Some(local("2027-01-15T00:00")), "{text}");
        assert_eq!(found.basis, DeadlineBasis::Ends, "{text}");
    }
    for text in [
        "Please reply by 15 January.",
        "Ответьте, пожалуйста, до 15 января.",
        "Дайте, будь ласка, відповідь до 15 січня.",
        "Odpovězte prosím do 15. ledna.",
    ] {
        let found = one(text);
        assert_eq!(found.at, Some(local("2027-01-15T23:59")), "{text}");
        assert_eq!(found.basis, DeadlineBasis::By, "{text}");
    }
}

#[test]
fn two_readings_are_both_given_and_the_earlier_counts() {
    let both = |first, second| [Some(local(first)), Some(local(second))];
    let slash = one("You must file the statement by 03/04/2027.");
    assert_eq!(times(&slash), both("2027-03-04T23:59", "2027-04-03T23:59"));
    // Only one reading is a date.
    let american = one("You must file the statement by 01/25/2027.");
    assert_eq!(times(&american), [Some(local("2027-01-25T23:59")), None]);
    // Nobody writes the month first with full stops.
    let czech = one("Fakturu prosím uhraďte do 3. 4. 2027, jinak službu odpojíme.");
    assert_eq!(times(&czech), [Some(local("2027-04-03T23:59")), None]);
    // Written on a Monday.
    let weekday = one("Please send it by Monday.");
    assert_eq!(
        times(&weekday),
        both("2026-12-28T23:59", "2027-01-04T23:59")
    );
}

#[test]
fn spans_are_read_in_words_and_working_days() {
    for (text, expected) in [
        (
            "Please send us your statement within three working days.",
            "2026-12-31T10:00",
        ),
        (
            "Please send us your statement within 5 business days.",
            "2027-01-04T10:00",
        ),
        (
            "Пришлите объяснение в течение двух недель.",
            "2027-01-11T10:00",
        ),
        ("Надішліть пояснення протягом 3-х днів.", "2026-12-31T10:00"),
        ("Pošlete nám vyjádření do týdne.", "2027-01-04T10:00"),
        ("Pošlete nám vyjádření do 48h.", "2026-12-30T10:00"),
    ] {
        assert_eq!(one(text).at, Some(local(expected)), "{text}");
    }
    let summer_time = Some("2027-03-27T10:00");
    let found = only(read_at(
        "Please reply within 2 days.",
        summer_time,
        summer_time,
    ));
    assert_eq!(found.at, Some(local("2027-03-29T10:00")));
}

#[test]
fn a_time_and_the_missing_year_are_understood() {
    let timed = one("You must return the form by 5 January 2027, 12:00.");
    assert_eq!(timed.at, Some(local("2027-01-05T12:00")));
    let zoned = one("Your server will be shut down on 5 January 2027 at 12:00 UTC.");
    assert_eq!(zoned.at, Some(local("2027-01-05T13:00")));
    let this_year = one("Please pay the invoice by 30 December.");
    assert_eq!(this_year.at, Some(local("2026-12-30T23:59")));
}

#[test]
fn short_forms_are_understood() {
    for (text, expected) in [
        ("Please reply by 5 p.m. tomorrow.", "2026-12-29T17:00"),
        ("Please reply by noon on 4 January.", "2027-01-04T12:00"),
        ("Please reply by Fri.", "2027-01-01T23:59"),
        ("Please reply by the 5th.", "2027-01-05T23:59"),
        ("Please reply by end of Friday.", "2027-01-01T23:59"),
        ("Please reply within 1.5 hours.", "2026-12-28T11:00"),
        ("Ответьте до 5-го числа.", "2027-01-05T23:59"),
        ("Ответьте в течение 1,5 часа.", "2026-12-28T11:00"),
        ("Надайте відповідь до пт.", "2027-01-01T23:59"),
        // The "z" is a word here and no time zone.
        ("Odpovězte do 17:00 z důvodu uzávěrky.", "2026-12-28T17:00"),
        // The range begins at nine.
        (
            "Сервер будет отключён 5 января с 9:00 до 14:00.",
            "2027-01-05T09:00",
        ),
    ] {
        assert_eq!(one(text).at, Some(local(expected)), "{text}");
    }
}

#[test]
fn a_day_that_does_not_exist_stays_unclear() {
    let found = one("You must pay by 31 February 2027.");
    assert_eq!(times(&found), [None, None]);
    assert!(found.quote.text.contains("31 February"));
}

#[test]
fn promises_and_sales_are_no_deadlines() {
    for text in [
        "Please send us a message. We answer within 24 hours.",
        "Мы ответим вам в течение 24 часов.",
        "Ми відповімо вам протягом 24 годин.",
        "Odpovíme vám do 24 hodin.",
        "Sale: 50 % off everything until 31 December!",
        "Скидки до 31 декабря, успейте купить!",
        "Знижки до 31 грудня, встигніть купити!",
        "Slevy platí do 31. prosince, nakupujte!",
        "Our office is closed until 5 January.",
        "We met on 5 January and it was lovely.",
    ] {
        let found = read_at(text, Some("2026-12-28T10:00"), None);
        assert!(found.is_empty(), "{text}: {found:?}");
    }
}

#[test]
fn at_once_is_the_moment_of_the_mail() {
    let found = one("You must act immediately, your server will be locked.");
    assert_eq!(
        (found.at, found.basis),
        (Some(monday()), DeadlineBasis::AtOnce)
    );
}

/// "Prosinec" is December in Czech and an old Slovenian word for January;
/// "listopad" is November in Czech and October in Croatian.
#[test]
fn a_month_is_read_in_the_language_of_the_mail() {
    let on = |day: &str, text: &str| {
        let found = only(read_at(text, Some(&format!("{day}T10:00")), None));
        let days = times(&found).map(|time| Some(time?.with_timezone(&Prague).date_naive()));
        days.map(|day| day.map(|day| day.to_string()))
    };
    let day = |day: &str| [Some(day.to_owned()), None];
    let parcel = "Balík SV 3492 0195 přiletěl, čeká na Vás do 26. prosince";
    assert_eq!(on("2026-12-20", parcel), day("2026-12-26"));
    let sign = "Podepište do 23. prosince";
    assert_eq!(on("2026-12-20", sign), day("2026-12-23"));
    let czech = "Dobrý den, prosíme, zaplaťte fakturu do 5. listopadu, jinak službu ukončíme.";
    assert_eq!(on("2026-09-20", czech), day("2026-11-05"));
    let croatian = "Poštovani, molimo vas da platite račun do 5. listopada, inače ćemo ukinuti \
                    vašu uslugu.";
    assert_eq!(on("2026-09-20", croatian), day("2026-10-05"));
}

/// "Failed in 3 minutes" says how long the work took.
#[test]
fn how_long_something_took_is_no_deadline() {
    let dates = |text: &str| read_at(text, Some("2026-12-28T10:00"), None).len();
    for text in [
        "The build failed in 2 minutes and 41 seconds.",
        "The backup failed after 3 hours.",
        "The job timed out after 60 minutes.",
        "The deploy failed in 3 hours and 12 minutes.",
        "Die Sicherung ist nach 12 Minuten fehlgeschlagen.",
        "Le build a échoué après 14 minutes.",
    ] {
        assert_eq!(dates(text), 0, "{text}");
    }
    for text in [
        "Payment failed, pay in 3 days.",
        "The payment has failed after 3 days we close your account.",
        "Your run will be aborted after 2 hours, please confirm.",
        "Your payment failed. We will try again in 3 days.",
        "Your server will be disabled in 3 days.",
        "Your server will be shut down in 30 minutes.",
    ] {
        assert_eq!(dates(text), 1, "{text}");
    }
    // The day on which it began is no second deadline.
    assert_eq!(
        dates("The certificate was renewed today and expires on 1 March 2027."),
        1
    );
}
