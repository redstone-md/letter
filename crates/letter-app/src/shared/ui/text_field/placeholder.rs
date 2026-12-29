use std::borrow::Cow;

use gpui::SharedString;

/// What an empty field says, and what a screen reader calls it.
pub enum Placeholder {
    /// The key of a text. It is looked up when it is shown, so it follows a
    /// change of the language.
    Key(&'static str),
    Words(SharedString),
}

impl Placeholder {
    pub(super) fn words(&self) -> SharedString {
        match self {
            Self::Key(key) => rust_i18n::t!(*key).into_owned().into(),
            Self::Words(words) => words.clone(),
        }
    }
}

impl From<&'static str> for Placeholder {
    fn from(key: &'static str) -> Self {
        Self::Key(key)
    }
}

impl From<String> for Placeholder {
    fn from(words: String) -> Self {
        Self::Words(words.into())
    }
}

impl From<Cow<'static, str>> for Placeholder {
    fn from(words: Cow<'static, str>) -> Self {
        Self::Words(words.into_owned().into())
    }
}
