//! Numbers that are two values or none.

use std::ops::RangeInclusive;

/// Four bare digits between these are a year more often than a value, and the
/// year of a footer changes once for every sender.
const YEARS: RangeInclusive<&str> = "1900"..="2100";
/// Signs between two numbers of one place: "120/80", "3-5".
const BETWEEN: [char; 3] = ['/', '-', '–'];
/// Longer numbers in such a pair are parts of a reference.
const MOST_OF_PAIR: usize = 4;

/// Both numbers of "120/80" in thousandths. "03/07" and "555-0199" are no
/// values.
pub(super) fn pair(word: &str) -> Option<(i64, i64)> {
    let word = word.trim_matches(|sign: char| !sign.is_ascii_digit());
    let (one, other) = word.split_once(BETWEEN)?;
    let number = |digits: &str| {
        let is_plain = (1..=MOST_OF_PAIR).contains(&digits.len())
            && digits.bytes().all(|digit| digit.is_ascii_digit())
            && (digits.len() == 1 || !digits.starts_with('0'));
        let number: i64 = digits.parse().ok().filter(|_| is_plain)?;
        Some(number * 1_000)
    };
    let values = (number(one)?, number(other)?);
    (!YEARS.contains(&one)).then_some(values)
}

/// "24/12" is the day before Christmas, "9/14" below "Copied:" is none.
pub(super) fn is_date((one, other): (i64, i64), is_labelled: bool) -> bool {
    let fits = |day: i64, month: i64| day <= 31_000 && month <= 12_000;
    fits(one, other) || (fits(other, one) && !is_labelled)
}

/// Dates, addresses, versions and the numbers of orders are written with
/// several signs, with letters before the first digit or with many digits.
pub(super) fn is_reference(word: &str) -> bool {
    let word = word.trim_matches(|sign: char| !sign.is_alphanumeric() && !"#№-−".contains(sign));
    let begins_otherwise = !word.starts_with(|sign: char| sign.is_ascii_digit() || sign == '-');
    let signs = word.chars().filter(|sign| ".,:/-–_'".contains(*sign));
    let digits = word.chars().filter(char::is_ascii_digit).count();
    begins_otherwise
        || signs.count() > 1
        || digits > 6
        || pair(word).is_some()
        || (word.len() > 1 && word.starts_with('0'))
        || word.contains(['/', '-', '–', ':'])
}

/// "2026" and "$2026" are both bare here, "2026GB" is not.
pub(super) fn is_bare_year(word: &str) -> bool {
    let digits = word.trim_matches(|sign: char| !sign.is_alphanumeric());
    digits.len() == 4 && YEARS.contains(&digits)
}
