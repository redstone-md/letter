//! What the data of the CLDR says about our languages. These are samples: they
//! show that the data is there and that the right rule is asked.

use chrono::{Datelike, Days, NaiveDate, NaiveDateTime, Weekday};
use letter_language::{Language, Rules, Shape, sentence};

fn rules(tag: &str) -> &'static Rules {
    Language::from_tag(tag).expect("a known language").rules()
}

fn at(year: i32, month: u32, day: u32) -> NaiveDateTime {
    let day = NaiveDate::from_ymd_opt(year, month, day).expect("a day");
    day.and_hms_opt(14, 5, 0).expect("a time")
}

#[test]
fn a_number_chooses_the_form_of_its_noun() {
    let forms = |tag: &str, numbers: &[u64]| -> Vec<&str> {
        numbers
            .iter()
            .map(|number| rules(tag).plural(*number))
            .collect()
    };
    let slavic = ["many", "one", "few", "many", "many", "one", "few"];
    assert_eq!(forms("ru", &[0, 1, 2, 5, 11, 21, 22]), slavic);
    assert_eq!(
        forms("pl", &[1, 2, 5, 21, 22]),
        ["one", "few", "many", "many", "few"]
    );
    assert_eq!(
        forms("cs", &[1, 2, 5, 21]),
        ["one", "few", "other", "other"]
    );
    assert_eq!(
        forms("sl", &[1, 2, 3, 5, 101]),
        ["one", "two", "few", "other", "one"]
    );
    assert_eq!(
        forms("lv", &[0, 1, 2, 11, 21]),
        ["zero", "one", "other", "zero", "one"]
    );
    assert_eq!(
        forms("cy", &[0, 1, 2, 3, 6]),
        ["zero", "one", "two", "few", "many"]
    );
    assert_eq!(
        forms("ga", &[1, 2, 3, 7, 11]),
        ["one", "two", "few", "many", "other"]
    );
    assert_eq!(forms("sr-Latn", &[1, 2, 5]), ["one", "few", "other"]);
    assert_eq!(forms("en", &[0, 1, 2]), ["other", "one", "other"]);
    assert_eq!(forms("fr", &[0, 1, 2]), ["one", "one", "other"]);
    assert_eq!(forms("is", &[1, 11, 21]), ["one", "other", "one"]);
}

#[test]
fn numbers_are_grouped_as_the_reader_expects() {
    for (tag, large, small) in [
        ("en", "1,120,341", "1.5"),
        ("de", "1.120.341", "1,5"),
        ("ru", "1\u{a0}120\u{a0}341", "1,5"),
        ("fr", "1\u{202f}120\u{202f}341", "1,5"),
    ] {
        assert_eq!(rules(tag).number(1_120_341), large, "{tag}");
        assert_eq!(rules(tag).decimal(1.46), small, "{tag}");
    }
    assert_eq!(rules("es").number(1140), "1140");
    assert_eq!(rules("de").decimal(3.02), "3");
    assert_eq!(rules("de").decimal(1140.4), "1.140");
    assert!(!rules("de").decimal(f64::NAN).is_empty());
}

#[test]
fn dates_keep_the_order_and_the_signs_of_the_language() {
    let moment = at(2026, 12, 28);
    for (tag, shape, words) in [
        ("en", Shape::WeekdayDay, "Monday 28 December"),
        ("en", Shape::ShortDate, "28 Dec 2026"),
        ("ru", Shape::Day, "28 декабря"),
        ("ru", Shape::Weekday, "пн"),
        ("de", Shape::Date, "28. Dezember 2026"),
        ("fi", Shape::Time, "14.05"),
        ("bg", Shape::WeekdayTime, "пн, 14:05"),
        ("hu", Shape::Day, "december 28."),
        ("el", Shape::Time, "14:05"),
        ("sr-Latn", Shape::Day, "28. decembar"),
        ("en-XA", Shape::Day, "28 December"),
        ("ga", Shape::Date, "28 Nollaig 2026"),
        ("lb", Shape::WeekdayDay, "Méindeg, 28. Dezember"),
        ("mt", Shape::ShortDay, "28 ta’ Diċ"),
    ] {
        let written = rules(tag).date(shape, moment);
        assert_eq!(written, words, "{tag} {shape:?}");
    }
    assert!(!rules("en").date(Shape::Date, NaiveDateTime::MAX).is_empty());
    assert_eq!(sentence("Seit 28. Dez.."), "Seit 28. Dez.");
}

#[test]
fn names_of_days_and_months_are_known_again_in_every_language() {
    for language in Language::all() {
        let rules = language.rules();
        for month in 1..=12 {
            for shape in [Shape::Day, Shape::Month] {
                let written = rules.date(shape, at(2026, month, 20));
                let words = written.split(|sign: char| sign.is_whitespace() || sign == ',');
                let found = words.filter(|word| word.chars().any(char::is_alphabetic));
                let mut found = found.filter_map(|word| rules.month_named(word));
                assert_eq!(found.next(), Some(month), "{language:?}: {written}");
            }
        }
        for day in 0..7 {
            let at = at(2026, 12, 28) + Days::new(day);
            for shape in [Shape::WholeWeekday, Shape::Weekday] {
                let written = rules.date(shape, at);
                let found = rules.weekday_named(&written);
                assert_eq!(found, Some(at.weekday()), "{language:?}: {written}");
            }
        }
    }
}

#[test]
fn a_name_may_be_cut_short_or_inflected_but_not_guessed() {
    assert_eq!(rules("ru").weekday_named("пятницу"), Some(Weekday::Fri));
    assert_eq!(rules("en").weekday_named("thurs"), Some(Weekday::Thu));
    assert_eq!(rules("cs").month_named("červen"), Some(6));
    assert_eq!(rules("cs").month_named("července"), Some(7));
    assert_eq!(rules("cs").month_named("unora"), Some(2));
    assert_eq!(rules("cs").month_named("čer"), None);
    assert_eq!(rules("en").weekday_named("thanks"), None);
    assert_eq!(rules("en").month_named("m"), None);
}

#[test]
fn lists_and_names_follow_the_language() {
    let names = ["Anna", "Björn", "Zoë"];
    assert_eq!(rules("de").list(names), "Anna, Björn und Zoë");
    assert_eq!(rules("ru").list(names), "Anna, Björn и Zoë");
    let sorted = |tag: &str| {
        let mut names = ["Zeta", "Ärzte", "Czech", "Čapek", "Arno"];
        names.sort_by(|one, other| rules(tag).compare(one, other));
        names
    };
    assert_eq!(sorted("de"), ["Arno", "Ärzte", "Čapek", "Czech", "Zeta"]);
    assert_eq!(sorted("sv"), ["Arno", "Čapek", "Czech", "Zeta", "Ärzte"]);
    assert_eq!(sorted("cs"), ["Arno", "Ärzte", "Czech", "Čapek", "Zeta"]);
}

#[test]
fn a_week_begins_where_it_begins_for_most_readers() {
    assert_eq!(rules("de").first_weekday(), Weekday::Mon);
    assert_eq!(rules("sr-Latn").first_weekday(), Weekday::Mon);
    assert_eq!(rules("en").first_weekday(), Weekday::Mon);
    assert_eq!(rules("pt").first_weekday(), Weekday::Sun);
}
