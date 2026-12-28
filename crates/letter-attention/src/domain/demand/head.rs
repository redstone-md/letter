//! `language.toml`: how a language is recognised and how far its pack is
//! trusted. All of them are read when Letter starts; the packs are not.

use serde::Deserialize;

use crate::model::language::Language;

/// What the words of a pack may decide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trust {
    /// Mail in which the pack finds nothing may pass as ordinary.
    Full,
    /// The pack may only raise mail; everything else stays in sight.
    Partial,
}

/// How a date in figures is meant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DateOrder {
    #[default]
    DayFirst,
    /// "01/15" and "15/01": in English both are written.
    MonthOrDay,
    /// "01.15." after "2027.01.15."
    YearFirst,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Head {
    pub name: String,
    pub trust: Trust,
    #[serde(default)]
    pub date_order: DateOrder,
    /// Languages no statistics can tell apart: their packs always run too.
    #[serde(default, deserialize_with = "Language::from_codes")]
    pub twins: Vec<Language>,
    /// Languages that a short text is easily taken for.
    #[serde(default, deserialize_with = "Language::from_codes")]
    pub relatives: Vec<Language>,
    /// A language that Letter does not know looks like this one, so a second
    /// opinion is asked before the pack may judge.
    #[serde(default)]
    pub has_lookalikes: bool,
    /// "5. Januar": nouns are written with a capital.
    #[serde(default)]
    pub capital_nouns: bool,
    /// Months and weekdays in every form that stands in a date. They are masked
    /// when two notices are compared, whatever language wrote them.
    #[serde(default)]
    pub months: Vec<String>,
    #[serde(default)]
    pub weekdays: Vec<String>,
    /// Every letter of the language outside a to z.
    pub letters: String,
    /// The most frequent words, the most frequent first.
    pub common: Vec<String>,
    /// Words of short business mail in which no frequent word may stand.
    #[serde(default)]
    pub mail: Vec<String>,
    /// What people answer in a word or two.
    #[serde(default)]
    pub answers: Vec<String>,
}
