//! The second opinion: `whatlang` counts letters and knows languages that
//! Letter does not.

use whatlang::{Info, Lang, detect};

use crate::model::language::Language;

/// `whatlang` calls short texts unreliable even when it is right about them.
const SURE: f64 = 0.35;

pub(super) enum Guess {
    /// One of the languages of Letter.
    Known(Language),
    /// A language that Letter does not have, such as Afrikaans.
    Foreign,
}

pub(super) struct Statistics(Option<Info>);

impl Statistics {
    pub(super) fn of(text: &str) -> Self {
        Self(detect(text))
    }

    pub(super) fn guess(&self) -> Option<Guess> {
        let info = self.0.as_ref()?;
        Some(known(info.lang()).map_or(Guess::Foreign, Guess::Known))
    }

    pub(super) fn is_reliable(&self) -> bool {
        self.0.as_ref().is_some_and(Info::is_reliable)
    }

    pub(super) fn is_likely(&self) -> bool {
        let info = self.0.as_ref();
        info.is_some_and(|info| info.is_reliable() || info.confidence() >= SURE)
    }
}

/// Whether `whatlang` can recognise the language at all.
pub(super) fn is_counted(language: Language) -> bool {
    !matches!(
        language,
        Language::Albanian
            | Language::Bosnian
            | Language::Icelandic
            | Language::Irish
            | Language::Maltese
            | Language::Luxembourgish
            | Language::Galician
            | Language::Basque
    )
}

fn known(language: Lang) -> Option<Language> {
    Some(match language {
        Lang::Eng => Language::English,
        Lang::Rus => Language::Russian,
        Lang::Ukr => Language::Ukrainian,
        Lang::Ces => Language::Czech,
        Lang::Deu => Language::German,
        Lang::Fra => Language::French,
        Lang::Spa => Language::Spanish,
        Lang::Ita => Language::Italian,
        Lang::Por => Language::Portuguese,
        Lang::Nld => Language::Dutch,
        Lang::Pol => Language::Polish,
        Lang::Ron => Language::Romanian,
        Lang::Hun => Language::Hungarian,
        Lang::Slk => Language::Slovak,
        Lang::Slv => Language::Slovene,
        Lang::Hrv => Language::Croatian,
        Lang::Srp => Language::Serbian,
        Lang::Mkd => Language::Macedonian,
        Lang::Bul => Language::Bulgarian,
        Lang::Ell => Language::Greek,
        Lang::Tur => Language::Turkish,
        Lang::Swe => Language::Swedish,
        Lang::Dan => Language::Danish,
        Lang::Nob => Language::Norwegian,
        Lang::Fin => Language::Finnish,
        Lang::Est => Language::Estonian,
        Lang::Lav => Language::Latvian,
        Lang::Lit => Language::Lithuanian,
        Lang::Cat => Language::Catalan,
        Lang::Bel => Language::Belarusian,
        Lang::Cym => Language::Welsh,
        _ => return None,
    })
}
