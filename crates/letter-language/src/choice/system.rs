use icu_locale_core::{LanguageIdentifier, subtags::script};

use super::Language;

/// Languages whose readers understand one of ours better than English. They
/// count only when the system names none of ours.
const RELATIVES: [(&str, &str); 20] = [
    ("an", "es"),
    ("ast", "es"),
    ("br", "fr"),
    ("co", "fr"),
    ("csb", "pl"),
    ("dsb", "de"),
    ("fo", "da"),
    ("frp", "fr"),
    ("fur", "it"),
    ("fy", "nl"),
    ("gsw", "de"),
    ("hsb", "de"),
    ("kl", "da"),
    ("li", "nl"),
    ("nds", "de"),
    ("oc", "fr"),
    ("rm", "de"),
    ("sc", "it"),
    ("se", "nb"),
    ("szl", "pl"),
];

/// The language of the system, or the nearest one that Letter speaks.
pub fn system_language() -> Language {
    let mut wishes: Vec<String> = sys_locale::get_locales().collect();
    if cfg!(all(unix, not(target_os = "macos"))) && has_latin_mark() {
        // The crate drops what stands behind @.
        for wish in wishes.iter_mut().filter(|wish| wish.starts_with("sr")) {
            "sr-Latn".clone_into(wish);
        }
    }
    nearest(wishes.iter().map(String::as_str), Language::has_texts)
}

/// `sr_RS@latin` is how Linux names Serbian in Latin letters.
fn has_latin_mark() -> bool {
    ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty())
        .is_some_and(|value| value.contains("@latin"))
}

fn nearest<'a>(
    wishes: impl Iterator<Item = &'a str> + Clone,
    is_spoken: impl Fn(Language) -> bool,
) -> Language {
    let spoken = |language: &Language| is_spoken(*language);
    let first = wishes.clone().filter_map(same).find(spoken);
    let related = || wishes.clone().filter_map(relative).find(spoken);
    first.or_else(related).unwrap_or(Language::ENGLISH)
}

/// `pt-BR` is `pt`. Some languages have several names, or an old one.
fn same(wish: &str) -> Option<Language> {
    let wish = LanguageIdentifier::try_from_str(wish).ok()?;
    let is_latin = wish.script == Some(script!("Latn"));
    let is_montenegrin = wish.region.is_some_and(|region| region.as_str() == "ME");
    let tag = match wish.language.as_str() {
        "sr" if is_latin || is_montenegrin && wish.script.is_none() => "sr-Latn",
        "sh" | "cnr" => "sr-Latn",
        "no" | "nn" => "nb",
        "mo" => "ro",
        other => return Language::from_tag(other),
    };
    Language::from_tag(tag)
}

fn relative(wish: &str) -> Option<Language> {
    let wish = LanguageIdentifier::try_from_str(wish).ok()?;
    let (_, relative) = RELATIVES
        .iter()
        .find(|(tag, _)| *tag == wish.language.as_str())?;
    Language::from_tag(relative)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choose(wishes: &[&str]) -> &'static str {
        nearest(wishes.iter().copied(), |_| true).tag()
    }

    #[test]
    fn the_system_names_languages_in_many_ways() {
        for (wish, language) in [
            ("pt-BR", "pt"),
            ("nn-NO", "nb"),
            ("no", "nb"),
            ("mo", "ro"),
            ("ro-MD", "ro"),
            ("sr-RS", "sr"),
            ("sr-Cyrl-ME", "sr"),
            ("sr-Latn-RS", "sr-Latn"),
            ("sr-ME", "sr-Latn"),
            ("en-US", "en"),
            ("ca-ES-valencia", "ca"),
            ("de-CH", "de"),
            ("gsw-CH", "de"),
            ("ja-JP", "en"),
            ("C", "en"),
            ("", "en"),
        ] {
            assert_eq!(choose(&[wish]), language, "{wish}");
        }
    }

    #[test]
    fn a_later_wish_that_is_spoken_goes_before_a_relative() {
        assert_eq!(choose(&["br-FR", "cy-GB"]), "cy");
        assert_eq!(choose(&["br-FR", "ja-JP"]), "fr");
        let english_only = |language| language == Language::ENGLISH;
        assert_eq!(nearest(["de-DE"].into_iter(), english_only).tag(), "en");
    }
}
