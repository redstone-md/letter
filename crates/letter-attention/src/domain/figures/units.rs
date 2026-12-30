//! Signs and short words that make a number a value.

/// Signs of money. The standard library has no test for them.
const MONEY: &str = "€$£¥₴₽₺₹₩₪₫₦₱₲₵₸₼₾₿";
/// None of these is also a common word beside a year.
const UNITS: [&str; 21] = [
    "kb", "mb", "gb", "tb", "pb", "kib", "mib", "gib", "tib", "ms", "kw", "kwh", "mwh", "w", "km",
    "kg", "ml", "°c", "°f", "m²", "m³",
];
const CURRENCIES: [&str; 31] = [
    "eur", "usd", "gbp", "chf", "czk", "kč", "pln", "zł", "uah", "грн", "rub", "руб", "byn", "huf",
    "ft", "ron", "lei", "bgn", "лв", "rsd", "din", "дин", "mkd", "ден", "sek", "nok", "dkk", "isk",
    "kr", "try", "tl",
];

pub(super) fn is_money(sign: char) -> bool {
    MONEY.contains(sign)
}

/// Whether a whole word is a unit or a currency.
pub(super) fn is_unit(word: &str) -> bool {
    let word = bare(word);
    let is_sign = !word.is_empty() && word.chars().all(is_money);
    is_sign || CURRENCIES.contains(&word.as_str()) || UNITS.contains(&word.as_str())
}

/// "EUR" and the end of "500EUR".
pub(super) fn is_currency(word: &str) -> bool {
    let word = bare(word);
    let unit = word.trim_start_matches(|sign: char| !sign.is_alphabetic());
    CURRENCIES.contains(&unit)
}

fn bare(word: &str) -> String {
    let signs = ['(', ')', '.', ',', ';', ':'];
    word.trim_matches(signs).to_lowercase()
}

/// "1. 12.", as Czech and others write a date.
pub(super) fn is_day_and_month(day: &str, month: &str) -> bool {
    let up_to = |word: &str, most: u8| {
        let word = word.trim_matches(['(', ')', ',', ';', ':']);
        let number = word.strip_suffix('.').and_then(|word| word.parse().ok());
        number.is_some_and(|number: u8| (1..=most).contains(&number))
    };
    up_to(day, 31) && up_to(month, 12)
}
