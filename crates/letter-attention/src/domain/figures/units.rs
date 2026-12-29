//! Signs and short words that make a number a value.

/// Signs of money. The standard library has no test for them.
const MONEY: &str = "€$£¥₴₽₺₹₩₪₫₦₱₲₵₸₼₾₿";
/// None of these is also a common word beside a year.
const UNITS: [&str; 52] = [
    "kb", "mb", "gb", "tb", "pb", "kib", "mib", "gib", "tib", "ms", "kw", "kwh", "mwh", "w", "km",
    "kg", "ml", "°c", "°f", "m²", "m³", "eur", "usd", "gbp", "chf", "czk", "kč", "pln", "zł",
    "uah", "грн", "rub", "руб", "byn", "huf", "ft", "ron", "lei", "bgn", "лв", "rsd", "din", "дин",
    "mkd", "ден", "sek", "nok", "dkk", "isk", "kr", "try", "tl",
];

pub(super) fn is_money(sign: char) -> bool {
    MONEY.contains(sign)
}

/// Whether a whole word is a unit or a currency.
pub(super) fn is_unit(word: &str) -> bool {
    let word = word
        .trim_matches(['(', ')', '.', ',', ';', ':'])
        .to_lowercase();
    let is_sign = !word.is_empty() && word.chars().all(is_money);
    is_sign || UNITS.contains(&word.as_str())
}
