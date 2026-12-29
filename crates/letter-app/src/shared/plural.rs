use std::borrow::Cow;

use letter_language::{Language, Rules};

/// The text that a number takes: `key.one`, `key.few`, `key.other` and so on,
/// as the CLDR names the forms of the language. `%{count}` holds the number.
pub fn plural(key: &str, count: u64) -> String {
    plural_with(key, count, &[])
}

/// The same for a text with more places than `%{count}`.
pub fn plural_with(key: &str, count: u64, places: &[(&str, &str)]) -> String {
    let here = Language::current();
    let text = form(here, key, count).or_else(|| form(Language::ENGLISH, key, count));
    let mut names = vec!["count"];
    let mut values = vec![grouped(count)];
    for (name, value) in places {
        names.push(name);
        values.push((*value).to_owned());
    }
    let text = text.unwrap_or_else(|| key.into());
    rust_i18n::replace_patterns(&text, &names, &values)
}

/// A language keeps its own words even when it lacks a rare form.
fn form(language: Language, key: &str, count: u64) -> Option<Cow<'static, str>> {
    let texts = crate::_rust_i18n_backend();
    let forms = [language.rules().plural(count), "other", "many"];
    let mut forms = forms.into_iter();
    forms.find_map(|form| texts.translate(language.tag(), &format!("{key}.{form}")))
}

/// 120341 as the reader groups it: `120,341` or `120 341`.
pub fn grouped(number: u64) -> String {
    Rules::current().number(number)
}

/// Words that begin a sentence.
pub fn capitalized(words: &str) -> String {
    let mut signs = words.chars();
    let first = signs.next().into_iter().flat_map(char::to_uppercase);
    first.chain(signs).collect()
}

#[cfg(test)]
mod tests {
    use rust_i18n::t;

    use super::*;

    #[test]
    fn a_language_without_a_text_shows_the_english_one() {
        let german = Language::from_tag("de").expect("German");
        assert!(german.has_texts() && !german.is_ready());
        assert_eq!(
            t!("rail.sync", locale = "de"),
            t!("rail.sync", locale = "en")
        );
        assert_eq!(form(german, "list.of_mail", 2), None);
    }
}
