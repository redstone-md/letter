//! Words that the engine must not see, because it changes them.

use std::{ops::Range, sync::LazyLock};

use regex::{Captures, Regex};

use super::{catalogue::LanguagePair, numbers::rewritten};

/// What must stand in the same order as before among its kind, so that two
/// people do not get the sum of each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// An address, an account, a code: like no other in the mail, so its place
    /// is free.
    Name,
    Number,
    Day,
}

/// A part of the original and what the translation says in its place.
pub struct Kept {
    pub kind: Kind,
    pub range: Range<usize>,
    pub text: String,
}

/// Links, addresses, accounts and telephone numbers. Words that mix alphabets
/// or hide signs are kept as well: a translation would clean a forged name and
/// make it look real.
const NAME: &str = concat!(
    r#"(?:(?i:https?://|www\.)[^\s<>]*[^\s<>.,;:!?)\]}'»“”"])"#,
    r"|[\w.+-]+@[\w-]+(?:\.[\w-]+)+",
    r"|\b[A-Z]{2}\d{2}(?: ?[A-Z0-9]{4}){3,7}(?: ?[A-Z0-9]{1,3})?\b",
    r"|\+\d[\d ()-]{6,}\d",
    r"|\b[\w-]+(?:\.[\w-]+)*\.[a-z]{2,24}\b(?:/[^\s<>]*[^\s<>.,;:!?)\]}])?",
    r"|\S*[\u{200B}-\u{200F}\u{202A}-\u{202E}\u{2060}-\u{2069}\u{FEFF}]\S*",
    r"|\b\w*(?:\p{Latin}\w*[\p{Cyrillic}\p{Greek}]|[\p{Cyrillic}\p{Greek}]\w*\p{Latin})\w*\b",
);
/// Order numbers and codes. After days, times and sums, which look alike.
const CODE: &str = concat!(
    r"\b\d+(?:[-/]\d+)*[-/]\d{4,}(?:/\d+)*\b|\b\d{5,}(?:[-/]\d+)*\b",
    r"|\b(?i:[A-Z]+[-_/]?\d[\w/-]*|\d+[-_/][A-Z]+[\w/-]*|[a-z]+(?:-[a-z]+)*-\d+)\b",
);
/// Alone it goes to the engine, which finds better words around it then.
const CLOCK: &str = r"\d{1,2}:\d{2}(?::\d{2})?";
/// "9.30 Uhr" goes to the engine too: it is no number.
const DOTTED: &str = r"\b\d{1,2}\.\d{2}\s?(?i:uhr|hod\p{L}*|h)\b";
/// "15. 1.", "15.01.2027", "2027-01-15", "1/15/27".
const DAY: &str = concat!(
    r"\b(?:0?[1-9]|[12]\d|3[01])\.\s?(?:0?[1-9]|1[0-2])\.(?:\s?(?:19|20)\d{2}\b|\d{2}\b|\B)",
    r"|\b\d{4}-\d{2}-\d{2}(?:T\d{2}:\d{2}(?::\d{2})?(?:Z|[+-]\d{2}:?\d{2})?)?\b",
    r"|\b\d{1,2}/\d{1,2}(?:/(?:19|20)?\d{2})?\b",
);
/// Three numbers and more, as in an account: "12/34-567890/0800".
const LONG: &str = r"\b\d+(?:[-/]\d+)*-\d{4,}/\d+\b";
const FIGURES: &str = concat!(
    r"(?:\B[-−+]|\b)(?:\d{1,3}(?:[ \u{a0}\u{2009}\u{202f}]\d{3})+(?:[.,]\d+)?",
    r"|\d+(?:[.,'’]\d+)*)",
);
/// Signs and short names of money. They mean the same everywhere and stay.
const SIGN: &str = "[€$£¥₽₴₺₹]";
const SHORT: &str = concat!(
    r"(?:EUR|USD|GBP|CHF|CZK|PLN|HUF|SEK|NOK|DKK|ISK|RON|BGN|RSD|BAM|MKD|TRY|RUB|UAH|JPY",
    r"|CNY|CAD|AUD|Kčs?|zł|Ft|kr|lei|Lei|KM)\b",
);
/// Money whose name is a word, which the engine translates.
const COINS: &str = concat!(
    r"(?i:euro\p{L}*|евро|dollar\p{L}*|доллар\p{L}*|долар\p{L}*|руб\p{L}*|р|грн|гривен\p{L}*",
    r"|корун\p{L}*|korun\p{L}*|kron\p{L}*|крон\p{L}*|zloty\p{L}*|złot\p{L}*|лв|лева|динар\p{L}*",
    r"|dinar\p{L}*|forint\p{L}*|frank\p{L}*|pound\p{L}*)\b",
);
/// Numbers that are no sums.
const NUMBER: &str = concat!(
    r"(?:\B[-−+]|\b)(?:\d{1,3}(?:[ \u{a0}\u{2009}\u{202f}]\d{3})+(?:[.,]\d+)?\b",
    r"|\d+(?:[.,'’]\d+)+[\p{L}°]*)",
);
/// The engine would write these with separators, or without a zero or a minus.
/// A year needs no such care.
const PLAIN: &str = r"\b0\d{2,}\b|\b(?:1[0-8]\d{2}|2[1-9]\d{2}|[3-9]\d{3})\b|\B[-−]\d+\b";

static KEPT: LazyLock<Regex> = LazyLock::new(|| {
    let after = format!(r"{FIGURES}(?:,[-–—]+)?\s?(?:{SIGN}|{SHORT})");
    let before = format!(r"(?:(?:\b[A-Z]{{1,2}})?{SIGN}|\b{SHORT})\s?{FIGURES}\b");
    let parts = [
        format!("(?P<name>{NAME}|{LONG})"),
        format!(r"(?P<day>(?:{DAY})(?:,?\s{CLOCK}\b)?|\b\d{{1,2}}:\d{{2}}:\d{{2}}\b)"),
        format!("(?P<money>{after}|{before})"),
        format!(r"(?P<sum>{FIGURES})\s?(?:{COINS})"),
        format!(r"(?P<share>{FIGURES}\s?[%‰])"),
        format!("(?P<clock>{DOTTED})"),
        format!("(?P<number>{NUMBER})"),
        format!("{CODE}|(?P<plain>{PLAIN})"),
    ];
    Regex::new(&parts.join("|")).expect("the pattern was tested")
});

/// What stays in a text, in order and apart from each other.
pub fn kept_in(text: &str, pair: &LanguagePair) -> Vec<Kept> {
    let found = KEPT.captures_iter(text);
    found.filter_map(|found| kept(text, &found, pair)).collect()
}

fn kept(text: &str, found: &Captures<'_>, pair: &LanguagePair) -> Option<Kept> {
    let is = |name: &str| found.name(name).map(|part| part.range());
    let number = |range: Range<usize>, is_amount| {
        let words = &text[range.clone()];
        Kept {
            kind: Kind::Number,
            text: rewritten(words, is_amount, pair).into_owned(),
            range,
        }
    };
    if is("clock").is_some() {
        return None;
    }
    if let Some(range) = is("money").or_else(|| is("sum")) {
        return Some(number(range, true));
    }
    if let Some(range) = is("share") {
        // The engine writes "20 %" in the way of the other language.
        let is_simple = |sign: char| sign.is_ascii_digit() || sign.is_whitespace() || sign == '%';
        return (!text[range.clone()].chars().all(is_simple)).then(|| number(range, true));
    }
    if let Some(range) = is("number").or_else(|| is("plain")) {
        return Some(number(range, false));
    }
    let day = is("day");
    let kind = day.as_ref().map_or(Kind::Name, |_| Kind::Day);
    let mut range = day.or_else(|| Some(found.get(0)?.range()))?;
    if kind == Kind::Day && text[range.clone()].ends_with('.') && ends_sentence(&text[range.end..])
    {
        range.end -= 1;
    }
    let text = text[range.clone()].to_owned();
    Some(Kept { kind, range, text })
}

/// The dot of "15. 1." is also that of the sentence.
fn ends_sentence(after: &str) -> bool {
    let next = after.trim_start();
    next.len() < after.len() && next.starts_with(char::is_uppercase) || next.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_and_days_are_found_with_what_belongs_to_them() {
        let pair = LanguagePair::new("de", "ru");
        for (text, expected) in [
            ("US$ 1.200 oder 500kr", vec!["US$ 1.200", "500kr"]),
            // The end of a longer word is no money.
            ("Okr 5.000", vec!["5.000"]),
            ("noch -5,50 € und 500,- Kč", vec!["-5,50 €", "500,- Kč"]),
            ("am 3.4. um 5 oder am 5. 4. Danke", vec!["3.4.", "5. 4"]),
            ("Version 1.2.3 vom 2027-01-15", vec!["1.2.3", "2027-01-15"]),
            ("12.500,50 und 12500,50", vec!["12.500,50", "12500,50"]),
            ("5000-12345 im Jahr 2027", vec!["5000-12345"]),
            ("um 9.30 Uhr, 14:05, 20 %, 3 Tage", vec![]),
        ] {
            let kept = kept_in(text, &pair);
            let words: Vec<_> = kept.iter().map(|it| &text[it.range.clone()]).collect();
            assert_eq!(words, expected, "{text}");
        }
    }
}
