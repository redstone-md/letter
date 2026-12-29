//! The texts of all languages, packed.

mod latin;
mod pack;
mod pseudo;

use std::{borrow::Cow, collections::HashMap, sync::OnceLock};

use rust_i18n::Backend;

use crate::Language;

type Table = HashMap<&'static str, String>;

static TABLES: [OnceLock<Option<Table>>; Language::COUNT] =
    [const { OnceLock::new() }; Language::COUNT];

/// Finds texts for `rust_i18n::t!`. A language is unpacked when it is first
/// spoken and stays, because all of them together take a few megabytes.
#[derive(Debug, Clone, Copy, Default)]
pub struct Texts;

impl Backend for Texts {
    fn available_locales(&self) -> Vec<Cow<'_, str>> {
        let spoken = Language::all().filter(|language| language.has_texts());
        spoken.map(|language| language.tag().into()).collect()
    }

    /// `None` when this language lacks the text; the caller falls back.
    fn translate(&self, locale: &str, key: &str) -> Option<Cow<'_, str>> {
        let texts = table(Language::from_tag(locale)?)?;
        texts.get(key).map(|text| text.as_str().into())
    }

    fn messages_for_locale(&self, locale: &str) -> Option<Vec<(Cow<'_, str>, Cow<'_, str>)>> {
        let texts = table(Language::from_tag(locale)?)?.iter();
        let texts = texts.map(|(key, text)| ((*key).into(), text.as_str().into()));
        Some(texts.collect())
    }
}

/// The language whose files a language is made of.
pub(crate) fn source(language: Language) -> Option<Language> {
    let source = match language.tag() {
        "sr-Latn" => Language::from_tag("sr")?,
        "en-XA" => Language::ENGLISH,
        _ => language,
    };
    pack::has(source.tag()).then_some(source)
}

/// Whether enough of a language is translated to offer it.
pub(crate) fn is_ready(language: Language) -> bool {
    source(language).is_some_and(|source| pack::is_ready(source.tag()))
}

fn table(language: Language) -> Option<&'static Table> {
    TABLES[language.index()]
        .get_or_init(|| {
            let mut texts = pack::read(source(language)?.tag())?;
            let change = match language.tag() {
                "sr-Latn" => latin::from_cyrillic,
                "en-XA" => pseudo::stretch,
                _ => return Some(texts),
            };
            texts.values_mut().for_each(|text| *text = change(text));
            Some(texts)
        })
        .as_ref()
}
