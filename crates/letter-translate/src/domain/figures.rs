//! Whether a translation still says the same figures.

use std::sync::LazyLock;

use regex::{Captures, Regex};

/// English and spoken Russian count the hours twice a day.
static HALF_DAY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"\b(1[0-2]|0?[1-9])((?::\d\d)?)\s?(?:",
        r"(?i:([ap])\.?m)\b|(?:час(?:ов|а)?\s)?(утра|вечера|дня|ночи)\b)",
    ))
    .expect("the pattern was tested")
});

/// "19:00" may become "19", and "09:30" may become "9:30".
static EMPTY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\d)[:.]00\b").expect("the pattern was tested"));
static LEADING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(^|[^\d.,])0(\d)\b").expect("the pattern was tested"));

/// Order and separators may differ, because "15. 1." may become "1/15" and
/// "1.249,50" may become "1249.50". A number whose digits changed places is
/// another number.
pub fn are_same(original: &str, translated: &str) -> bool {
    let (original, translated) = (plain(original), plain(translated));
    let sorted = |text: &str| {
        let mut digits: Vec<_> = text.chars().filter_map(|sign| sign.to_digit(10)).collect();
        digits.sort_unstable();
        digits
    };
    let together: String = translated
        .chars()
        .filter(|sign| !matches!(sign, '.' | ',' | ' ' | '\u{a0}' | '\u{202f}' | '\'' | '’'))
        .collect();
    let mut numbers = original.split(|sign: char| !sign.is_ascii_digit());
    sorted(&original) == sorted(&translated)
        && numbers.all(|number| number.len() < 2 || together.contains(number))
}

fn plain(text: &str) -> String {
    let text = HALF_DAY.replace_all(text, |time: &Captures<'_>| {
        let hour: u32 = time[1].parse().unwrap_or_default();
        let half = time.get(3).or(time.get(4)).map_or("", |half| half.as_str());
        let is_later = ["p", "P", "вечера", "дня"].contains(&half);
        format!("{}{}", hour % 12 + if is_later { 12 } else { 0 }, &time[2])
    });
    let text = EMPTY.replace_all(&text, "$1");
    LEADING.replace_all(&text, "$1$2").into_owned()
}

#[cfg(test)]
mod tests {
    use super::are_same;

    #[test]
    fn a_time_may_be_told_another_way_and_a_number_may_not_change() {
        for (original, translated) in [
            ("um 19 Uhr", "at 7 p.m."),
            ("um 19 Uhr", "в 7 часов вечера"),
            ("von 09:30 bis 18:00", "from 9:30 a.m. to 6 pm"),
            ("12.450,50 Kč do 15. 1.", "CZK 12,450.50 by 1/15"),
        ] {
            assert!(are_same(original, translated), "{translated}");
        }
        for (original, translated) in [
            ("um 19 Uhr", "at 7 a.m."),
            ("12450 Kč", "12540 CZK"),
            ("1,05 €", "1,5 €"),
        ] {
            assert!(!are_same(original, translated), "{translated}");
        }
    }
}
