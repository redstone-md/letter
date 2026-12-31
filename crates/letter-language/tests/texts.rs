//! Compares the texts of every language with the English ones.
//!
//! `cargo test -p letter-language` names every mistake with its file.
//! Languages other than English and Russian may lack texts: they are shown in
//! English until somebody translates them. With `LETTER_TEXTS=complete` that
//! is a mistake, too.

use std::collections::{BTreeMap, BTreeSet};

use letter_language::{Language, Texts};
use rust_i18n::Backend;

/// Written together with the code.
const ALWAYS_COMPLETE: [&str; 2] = ["en", "ru"];
const FORMS: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];
/// Larger numbers bring no form that these lack, but for a rare one of a
/// million, for which the texts of `other` serve.
const NUMBERS: std::ops::Range<u64> = 0..1000;

type Table = BTreeMap<String, String>;

fn table(tag: &str) -> Table {
    let texts = Texts
        .messages_for_locale(tag)
        .expect("a language with texts");
    let texts = texts.into_iter();
    texts
        .map(|(key, text)| (key.into_owned(), text.into_owned()))
        .collect()
}

/// The names in `%{name}`.
fn places(text: &str) -> BTreeSet<&str> {
    let parts = text.split("%{").skip(1);
    parts
        .filter_map(|part| part.split_once('}'))
        .map(|(name, _)| name)
        .collect()
}

/// Keys whose text depends on a number, without the form.
fn counted(english: &Table) -> BTreeSet<&str> {
    let bases = english.keys().filter_map(|key| key.strip_suffix(".one"));
    let has = |base: &str, form: &str| english.contains_key(&format!("{base}.{form}"));
    bases
        .filter(|base| has(base, "other") || has(base, "many"))
        .collect()
}

fn split_form<'a>(key: &'a str, counted: &BTreeSet<&str>) -> Option<(&'a str, &'a str)> {
    let (base, form) = key.rsplit_once('.')?;
    (FORMS.contains(&form) && counted.contains(base)).then_some((base, form))
}

struct Check<'a> {
    language: Language,
    english: &'a Table,
    texts: Table,
    counted: &'a BTreeSet<&'a str>,
    /// Every form that the language has, with how many numbers take it.
    forms: BTreeMap<&'static str, usize>,
    mistakes: Vec<String>,
}

impl<'a> Check<'a> {
    fn new(language: Language, english: &'a Table, counted: &'a BTreeSet<&'a str>) -> Self {
        let mut forms = BTreeMap::new();
        for number in NUMBERS {
            *forms.entry(language.rules().plural(number)).or_default() += 1;
        }
        Self {
            language,
            english,
            texts: table(language.tag()),
            counted,
            forms,
            mistakes: Vec::new(),
        }
    }

    fn say(&mut self, key: &str, what: &str) {
        let tag = self.language.tag();
        self.mistakes.push(format!("{tag}: {key}: {what}"));
    }

    fn compare_plain(&mut self) {
        for (key, text) in self.texts.clone() {
            if split_form(&key, self.counted).is_some() {
                continue;
            }
            match self.english.get(&key) {
                None => self.say(&key, "English has no such key"),
                Some(english) if places(english) != places(&text) => {
                    self.say(&key, &format!("has not the places of “{english}”"));
                }
                Some(_) => {}
            }
        }
    }

    fn compare_counted(&mut self) {
        let forms = self.forms.clone();
        for base in self.counted {
            let known = |form: &str| self.texts.get(&format!("{base}.{form}")).cloned();
            let written: Vec<_> = FORMS
                .into_iter()
                .filter_map(|form| Some((form, known(form)?)))
                .collect();
            if written.is_empty() {
                continue;
            }
            for form in forms.keys() {
                if !written.iter().any(|(other, _)| other == form) {
                    self.say(base, &format!("lacks the form “{form}”"));
                }
            }
            let model = |form: &str| self.english.get(&format!("{base}.{form}"));
            let model = model("other").or_else(|| model("many"));
            let wanted = places(model.expect("a counted text has it"));
            for (form, text) in &written {
                // The word for one thing may stand in place of the number, but
                // only where no other number takes the same form.
                let is_of_one_number = forms.get(form) == Some(&1);
                let mut held = places(text);
                if is_of_one_number && wanted.contains("count") {
                    held.insert("count");
                }
                if held != wanted {
                    self.say(
                        &format!("{base}.{form}"),
                        &format!("needs the places {wanted:?}"),
                    );
                }
                if !forms.contains_key(form) && !["many", "other"].contains(form) {
                    self.say(&format!("{base}.{form}"), "this language has no such form");
                }
            }
        }
    }

    fn missing(&self) -> Vec<String> {
        let has = |base: &str| {
            let mut forms = FORMS.into_iter();
            forms.any(|form| self.texts.contains_key(&format!("{base}.{form}")))
        };
        let keys = self
            .english
            .keys()
            .filter(|key| match split_form(key, self.counted) {
                Some((base, form)) => form == "one" && !has(base),
                None => !self.texts.contains_key(*key),
            });
        keys.cloned().collect()
    }
}

#[test]
fn every_language_has_the_places_and_forms_of_the_english_texts() {
    let english = table("en");
    let counted = counted(&english);
    let is_strict = std::env::var("LETTER_TEXTS").is_ok_and(|wish| wish == "complete");
    let mut mistakes = Vec::new();
    for language in Language::all().filter(|language| language.has_texts()) {
        let mut check = Check::new(language, &english, &counted);
        check.compare_plain();
        check.compare_counted();
        let missing = check.missing();
        if !missing.is_empty() {
            let tag = language.tag();
            println!(
                "{tag}: {} of {} texts are missing",
                missing.len(),
                english.len()
            );
            if is_strict || ALWAYS_COMPLETE.contains(&tag) {
                let missing = missing
                    .iter()
                    .map(|key| format!("{tag}: {key}: is missing"));
                check.mistakes.extend(missing);
            }
        }
        mistakes.append(&mut check.mistakes);
    }
    assert!(mistakes.is_empty(), "\n{}", mistakes.join("\n"));
}

/// A language that falls behind the English texts leaves the settings without
/// a word, and its readers get another one.
#[test]
fn the_settings_offer_every_language() {
    let offered = Language::offered();
    let lost: Vec<_> = Language::all()
        .filter(|language| !offered.contains(language))
        .collect();
    assert!(lost.is_empty(), "not offered: {lost:?}");
}

#[test]
fn no_text_begins_or_ends_with_a_space() {
    for language in Language::all().filter(|language| language.has_texts()) {
        for (key, text) in table(language.tag()) {
            assert_eq!(text, text.trim(), "{language:?}: {key}");
        }
    }
}

#[test]
fn a_missing_text_is_left_to_the_caller() {
    assert_eq!(Texts.translate("ru", "no.such_key"), None);
    assert_eq!(Texts.translate("xx", "place.spam"), None);
    assert!(Texts.translate("en", "place.spam").is_some());
}
