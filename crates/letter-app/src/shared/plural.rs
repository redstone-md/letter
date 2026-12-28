use rust_i18n::t;

/// Picks the text for a number: `key.one`, `key.few` or `key.many`.
///
/// Every language file holds all three. English repeats `many` under `few`.
/// The text may contain `%{count}`.
pub fn plural(key: &str, count: u64) -> String {
    let form = form(&rust_i18n::locale(), count);
    t!(format!("{key}.{form}"), count = grouped(count)).into_owned()
}

fn form(locale: &str, count: u64) -> &'static str {
    if locale != "ru" {
        return if count == 1 { "one" } else { "many" };
    }
    match (count % 10, count % 100) {
        (1, rest) if rest != 11 => "one",
        (2..=4, rest) if !(12..=14).contains(&rest) => "few",
        _ => "many",
    }
}

/// 120341 becomes `120 341`, with a space that does not break.
pub fn grouped(number: u64) -> String {
    let digits = number.to_string();
    let mut text = String::with_capacity(digits.len() + digits.len() / 3 * 2);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push('\u{a0}');
        }
        text.push(digit);
    }
    text
}

/// Words that begin a sentence.
pub fn capitalized(words: &str) -> String {
    let mut signs = words.chars();
    let first = signs.next().into_iter().flat_map(char::to_uppercase);
    first.chain(signs).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn russian_has_three_forms_and_the_teens_take_the_last() {
        let forms: Vec<_> = [1, 2, 5, 11, 12, 21, 22, 111, 114]
            .map(|count| form("ru", count))
            .to_vec();
        assert_eq!(
            forms,
            [
                "one", "few", "many", "many", "many", "one", "few", "many", "many"
            ]
        );
        assert_eq!(grouped(1_120_341), "1\u{a0}120\u{a0}341");
    }
}
