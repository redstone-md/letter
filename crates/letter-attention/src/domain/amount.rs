//! Amounts of money in a text, for the search `has:amount`.

use std::sync::LazyLock;

use letter_core::MessageContent;

use super::expression::Expression;

/// "1 234,50", "1.234", "12.5" and "500,-".
const NUMBER: &str = r"(?:\d{1,3}(?:[ \x{a0}\x{202f}.,'’]\d{3})+|\d+)(?:[.,]\d{1,2})?(?:,[-–—]+)?";
/// Codes and signs stand on either side of the number.
const SIGNS: &str = r"(?:[€£¥₽₴₸₺]|[A-Z]{0,2}\$)";
const CODES: &str = r"(?:eur|usd|gbp|chf|czk|uah|rub|rur|pln|huf|kč|zł)";
/// "р." is left out: behind a Ukrainian number it is a year.
const NAMES: &str = r"(?:euros?|dollars?|pounds?|crowns?|korun\w*|руб(?:л\w*)?|коп(?:ее?к\w*|ійк\w*)?|гривен\w*|гривн\w*|гривень|грн|долл\w*|долар\w*|евро|євро|крон\w*|злот\w*)";
const SCALE: &str = r"(?:(?:k|tis|mil|mio|bn|тыс|тис|млн|млрд)\b\.?\s?)?";

static AMOUNT: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(&format!(
        r"(?i)(?:{SIGNS}\s?\d|\b{CODES}\s?{NUMBER}\b|\b{NUMBER}\s?{SCALE}(?:{SIGNS}|(?:{CODES}|{NAMES})\b))"
    ))
    .expect("constant pattern")
});

/// A whole amount with its sign or code, as it is written.
static WRITTEN: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(&format!(
        r"(?i)(?:{SIGNS}\s?{NUMBER}|\b{CODES}\s?{NUMBER}|\b{NUMBER}\s?{SCALE}(?:{SIGNS}|(?:{CODES}|{NAMES})\b))"
    ))
    .expect("constant pattern")
});

/// The first amount of money that a text names, as it is written there.
pub fn first_amount(text: &str) -> Option<&str> {
    WRITTEN.find(text).map(|found| found.as_str())
}

/// A hundred thousand of a strong currency or more.
pub(crate) fn names_fortune(text: &str) -> bool {
    static FORTUNE: LazyLock<Expression> = LazyLock::new(|| {
        let gap = r"[ \x{a0}\x{202f}.,'’]?";
        let number = format!(r"[1-9]\d{{2}}{gap}\d{{3}}|[1-9]\d{{0,2}}(?:{gap}\d{{3}}){{2,3}}");
        let sign =
            r"(?:[€£]|[a-z]{0,2}\$|eur|usd|gbp|euros?|dollars?|pounds?|евро|євро|долл\w*|долар\w*)";
        Expression::new(&format!(
            r"(?i)(?:{sign}\s?(?:{number})\b|\b(?:{number})\s?{sign})"
        ))
        .expect("constant pattern")
    });
    FORTUNE.is_match(text)
}

/// Whether the subject or a displayed version of the text names a price, a sum
/// or a balance.
pub(crate) fn names_amount(content: &MessageContent) -> bool {
    std::iter::once(content.subject.as_str())
        .chain(content.alternatives.iter().map(|part| part.text.as_str()))
        .any(|text| AMOUNT.is_match(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stands_in(subject: &str) -> bool {
        names_amount(&MessageContent {
            subject: subject.into(),
            ..MessageContent::default()
        })
    }

    #[test]
    fn sums_are_known_in_four_languages() {
        for text in [
            "Total: €12.50",
            "Invoice over $1,234.00 is due",
            "Please pay EUR 40",
            "It costs 15 dollars",
            "K úhradě 1 234,50 Kč",
            "Cena 500,- Kč včetně DPH",
            "Zaplaťte 200 korun",
            "К оплате: 1\u{a0}500 ₽",
            "Списано 300 руб. со счёта",
            "Бюджет 2 млн рублей",
            "До сплати 250 грн",
            "Рахунок на 90 гривень",
        ] {
            assert!(stands_in(text), "{text}");
        }
    }

    #[test]
    fn an_amount_is_taken_out_whole() {
        for (text, amount) in [
            ("Invoice over $1,234.00 is due", "$1,234.00"),
            ("Please pay EUR 40 today", "EUR 40"),
            ("К оплате: 1\u{a0}500 ₽, спасибо", "1\u{a0}500 ₽"),
            ("K úhradě 1 234,50 Kč", "1 234,50 Kč"),
        ] {
            assert_eq!(first_amount(text), Some(amount), "{text}");
        }
        assert_eq!(first_amount("Case 4711 of 3.11.2025"), None);
    }

    #[test]
    fn a_fortune_has_six_digits_and_a_strong_currency() {
        for text in [
            "1.200.000 euros",
            "750,000 dollars",
            "USD 4 500 000",
            "€250000",
        ] {
            assert!(names_fortune(text), "{text}");
        }
        for text in ["12.500 EUR", "900 000 Kč", "case 1200000", "99,000 USD"] {
            assert!(!names_fortune(text), "{text}");
        }
    }

    #[test]
    fn other_numbers_are_no_money() {
        for text in [
            "Your code is 482913",
            "Case 4711 of 3.11.2025",
            "Станом на 2025 р. змін немає",
            "Volume 20 %, 5 rubrics, 12 europallets",
            "HOME=$HOME; server 192.0.2.7 is up for 30 days",
        ] {
            assert!(!stands_in(text), "{text}");
        }
    }
}
