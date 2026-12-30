use std::fmt;

use crate::texts;

/// A language of the interface.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Language(usize);

struct Entry {
    tag: &'static str,
    /// As its speakers call it.
    name: &'static str,
}

const fn entry(tag: &'static str, name: &'static str) -> Entry {
    Entry { tag, name }
}

const ENTRIES: [Entry; 41] = [
    entry("be", "Беларуская"),
    entry("bg", "Български"),
    entry("bs", "Bosanski"),
    entry("ca", "Català"),
    entry("cs", "Čeština"),
    entry("cy", "Cymraeg"),
    entry("da", "Dansk"),
    entry("de", "Deutsch"),
    entry("el", "Ελληνικά"),
    entry("en", "English"),
    entry("es", "Español"),
    entry("et", "Eesti"),
    entry("eu", "Euskara"),
    entry("fi", "Suomi"),
    entry("fr", "Français"),
    entry("ga", "Gaeilge"),
    entry("gl", "Galego"),
    entry("hr", "Hrvatski"),
    entry("hu", "Magyar"),
    entry("is", "Íslenska"),
    entry("it", "Italiano"),
    entry("lb", "Lëtzebuergesch"),
    entry("lt", "Lietuvių"),
    entry("lv", "Latviešu"),
    entry("mk", "Македонски"),
    entry("mt", "Malti"),
    entry("nb", "Norsk bokmål"),
    entry("nl", "Nederlands"),
    entry("pl", "Polski"),
    entry("pt", "Português"),
    entry("ro", "Română"),
    entry("ru", "Русский"),
    entry("sk", "Slovenčina"),
    entry("sl", "Slovenščina"),
    entry("sq", "Shqip"),
    entry("sr", "Српски"),
    entry("sr-Latn", "Srpski (latinica)"),
    entry("sv", "Svenska"),
    entry("tr", "Türkçe"),
    entry("uk", "Українська"),
    entry("en-XA", "[Éñĝļîšĥ]"),
];

impl Language {
    pub const ENGLISH: Self = Self(9);
    pub const RUSSIAN: Self = Self(31);
    /// English with accents and longer words. It shows what is cut off, what
    /// stands in the code and which letters are missing. Nobody is offered it.
    pub const PSEUDO: Self = Self(ENTRIES.len() - 1);

    /// Every language that people speak. Serbian is here in both alphabets.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..Self::PSEUDO.0).map(Self)
    }

    /// Those that are translated, in the order of their names.
    pub fn offered() -> Vec<Self> {
        let mut offered: Vec<_> = Self::all().filter(|it| it.is_ready()).collect();
        let rules = Self::ENGLISH.rules();
        offered.sort_by(|a, b| rules.compare(a.name(), b.name()));
        offered
    }

    /// The language with exactly this tag, as the settings keep it.
    pub fn from_tag(tag: &str) -> Option<Self> {
        ENTRIES.iter().position(|it| it.tag == tag).map(Self)
    }

    /// The one that the interface speaks now.
    pub fn current() -> Self {
        Self::from_tag(&rust_i18n::locale()).unwrap_or(Self::ENGLISH)
    }

    pub fn tag(self) -> &'static str {
        ENTRIES[self.0].tag
    }

    pub fn name(self) -> &'static str {
        ENTRIES[self.0].name
    }

    /// Whether nearly every text is translated. Before that only the settings
    /// file chooses the language, so that its translator sees it.
    pub fn is_ready(self) -> bool {
        texts::is_ready(self)
    }

    /// Whether there is any text.
    pub fn has_texts(self) -> bool {
        texts::source(self).is_some()
    }

    pub(crate) const COUNT: usize = ENTRIES.len();

    pub(crate) fn index(self) -> usize {
        self.0
    }
}

impl fmt::Debug for Language {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.tag())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_and_the_pseudo_language_have_their_places() {
        assert_eq!(Language::ENGLISH.tag(), "en");
        assert_eq!(Language::RUSSIAN.tag(), "ru");
        assert_eq!(Language::PSEUDO.tag(), "en-XA");
        assert!(!Language::offered().contains(&Language::PSEUDO));
    }
}
