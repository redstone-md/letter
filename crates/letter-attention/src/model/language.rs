//! The languages Letter can hear, whether or not it may judge them.

use serde::{Deserialize, Deserializer, Serialize};

/// Hands every language with its code of ISO 639-1 to the macro `$then`, so
/// that the list stands in one place.
macro_rules! with_languages {
    ($then:ident) => {
        $then! {
            English "en",
            Russian "ru",
            Ukrainian "uk",
            Czech "cs",
            German "de",
            French "fr",
            Spanish "es",
            Italian "it",
            Portuguese "pt",
            Dutch "nl",
            Polish "pl",
            Romanian "ro",
            Hungarian "hu",
            Slovak "sk",
            Slovene "sl",
            Croatian "hr",
            Serbian "sr",
            Bosnian "bs",
            Macedonian "mk",
            Bulgarian "bg",
            Albanian "sq",
            Greek "el",
            Turkish "tr",
            Swedish "sv",
            Danish "da",
            Norwegian "nb",
            Finnish "fi",
            Estonian "et",
            Latvian "lv",
            Lithuanian "lt",
            Icelandic "is",
            Irish "ga",
            Welsh "cy",
            Maltese "mt",
            Luxembourgish "lb",
            Catalan "ca",
            Galician "gl",
            Basque "eu",
            Belarusian "be",
        }
    };
}
pub(crate) use with_languages;

macro_rules! define {
    ($($name:ident $code:literal),* $(,)?) => {
        /// Stored by its name. Of two languages that fit equally well the
        /// first one counts.
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
        )]
        #[serde(rename_all = "snake_case")]
        pub enum Language {
            $($name),*
        }

        impl Language {
            pub const ALL: [Self; [$($code),*].len()] = [$(Self::$name),*];

            /// The code of ISO 639-1, which also names the folder of the words.
            pub fn code(self) -> &'static str {
                match self {
                    $(Self::$name => $code),*
                }
            }
        }
    };
}
with_languages!(define);

impl Language {
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|known| known.code() == code)
    }

    /// For lists that write `["hr", "bs"]`.
    pub(crate) fn from_codes<'de, D: Deserializer<'de>>(source: D) -> Result<Vec<Self>, D::Error> {
        let codes = Vec::<String>::deserialize(source)?;
        let known = codes.iter().map(|code| {
            let unknown = || serde::de::Error::custom(format!("no language has the code {code:?}"));
            Self::from_code(code).ok_or_else(unknown)
        });
        known.collect()
    }
}
