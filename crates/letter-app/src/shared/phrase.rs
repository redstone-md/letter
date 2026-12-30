//! Signs between texts that each language sets in its own way.

use letter_language::{Language, Rules};
use rust_i18n::t;

/// `Mailbox: 3 messages`. French puts a space before the colon.
pub fn colon(first: impl AsRef<str>, second: impl AsRef<str>) -> String {
    colon_in(Language::current(), first, second)
}

/// The same for somebody who reads another language.
pub fn colon_in(language: Language, first: impl AsRef<str>, second: impl AsRef<str>) -> String {
    t!(
        "phrase.colon",
        locale = language.tag(),
        first = first.as_ref(),
        second = second.as_ref()
    )
    .into_owned()
}

/// `Anna, Ben and Cem`, for a list that is whole. A list of remarks, or one
/// that is cut, has commas only.
pub fn list<T: AsRef<str>>(items: impl IntoIterator<Item = T>) -> String {
    Rules::current().list(items)
}
