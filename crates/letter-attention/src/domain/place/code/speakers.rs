//! What speaks against a code, language by language. "Врати" is a door in
//! Bulgarian and "go back" in Macedonian, so only the languages that name the
//! code are asked.

use std::{ops::Range, sync::LazyLock};

use super::whole_words;
use crate::domain::wording::{EVERY_LANGUAGE, Languages, List, Part, Phrase, Text};

/// "Order code", "Zugangscode", "code of the building".
fn tied_to_name(word: List) -> Phrase {
    // "Bestätigungscode", "Chirpline-code" as well.
    let name = format!(r"\w*(?:{}|{})", List::Code, List::Whole);
    whole_words(format!(
        r"(?:{word}(?:[\s'-]+(?:[\w-]+\s+)?)?{name}|{name}\s+(?:[^\W\d]{{1,4}}['\s]+){{0,3}}{word})"
    ))
}

static PIN: LazyLock<Phrase> = LazyLock::new(|| whole_words("(?i:pin|пин|пін)"));
static OTHER: LazyLock<Phrase> = LazyLock::new(|| whole_words(List::Other));
static OF_ANOTHER_KIND: LazyLock<Phrase> = LazyLock::new(|| tied_to_name(List::Other));
static PLACE: LazyLock<Phrase> = LazyLock::new(|| whole_words(List::Place));
static ACCESS: LazyLock<Phrase> = LazyLock::new(|| tied_to_name(List::Access));
static TOLD: LazyLock<Phrase> = LazyLock::new(|| whole_words(List::Told));
static PASSWORD: LazyLock<Phrase> = LazyLock::new(|| whole_words(List::Password));
/// "Your Hotel Birch account".
static ACCOUNT_OF: LazyLock<Phrase> = LazyLock::new(|| {
    let (account, lasting) = (List::Account, List::Lasting);
    let capital = r"(?-i:\p{Lu})\w*";
    Phrase::new(&format!(
        r"\b(?:{account}\s+(?:{capital}\s+)?(?P<behind>{lasting})|(?P<before>{lasting})(?:\s+{capital}){{0,2}}\s+{account})\b"
    ))
});

/// The words for something lasting that are part of a name in this mail: people
/// sign in to "your Hotel Birch account" with a password.
pub(super) fn names_of_accounts<'t>(text: &'t Text<'_>) -> Vec<&'t str> {
    if !PASSWORD.is_match(text.all()) {
        return Vec::new();
    }
    let names = ACCOUNT_OF
        .find_iter(text.all())
        .filter_map(|found| found.name("behind").or(found.name("before")))
        .map(|name| text.part(name).as_str())
        .filter(|name| name.starts_with(char::is_uppercase));
    names.collect()
}

/// The languages that name a code in a text. "Code" is one in five of them.
#[derive(Clone, Copy)]
pub(super) struct Speakers(Languages);

impl Speakers {
    pub const NONE: Self = Self(0);

    pub fn or(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// The languages that ask to type something, for a number without a name.
    pub fn asking(text: Part<'_>) -> Self {
        Self(text.languages_of(List::Typing))
    }

    /// Whether a word of a list stands in a part, as a word of its own. "Your
    /// customer account" is an account.
    pub fn name_beside_accounts(self, list: List, part: Part<'_>) -> bool {
        let mut words = part.words_of(list, self.0).peekable();
        if words.peek().is_none() {
            return false;
        }
        let accounts: Vec<_> = part.words_of(List::Account, EVERY_LANGUAGE).collect();
        words.any(|word| {
            !is_app(part, word.end)
                && !accounts
                    .iter()
                    .any(|account| account.start < word.end && word.start < account.end)
        })
    }

    /// The words of a list in these languages.
    pub fn words_of(self, list: List, part: Part<'_>) -> impl Iterator<Item = Range<usize>> {
        part.words_of(list, self.0)
    }

    pub fn name(self, list: List, part: Part<'_>) -> bool {
        self.words_of(list, part).next().is_some()
    }

    pub fn of(text: Part<'_>) -> Self {
        if PIN.is_match(text) {
            return Self(EVERY_LANGUAGE);
        }
        Self(text.languages_of(List::Code) | text.languages_of(List::Whole))
    }

    pub fn are_silent(self) -> bool {
        self.0 == 0
    }

    /// "Order code", "code of the building". A customer or a bank elsewhere in
    /// the sentence says nothing: people sign in there.
    pub fn name_another_kind(self, line: Part<'_>) -> bool {
        self.tie(line, List::Other, &OF_ANOTHER_KIND)
    }

    /// "Your order", in whatever place of the line.
    pub fn mention_another_kind(self, line: Part<'_>) -> bool {
        OTHER.is_match_in(line, self.0)
    }

    /// A locker or a till, where a code is shown some day. People sign in to "the
    /// locker app".
    pub fn name_a_place(self, text: Part<'_>) -> bool {
        each(self.0 & text.languages_of(List::Place)).any(|language| {
            let mut places = PLACE.find_iter_in(text, language);
            places.any(|place| !is_app(text, place.range().end))
        })
    }

    /// "Access code", which opens a door or a network more often than an account.
    pub fn name_access(self, line: Part<'_>) -> bool {
        self.tie(line, List::Access, &ACCESS)
    }

    /// A stay, a meeting, a licence: their codes are good for days. The names of
    /// senders whose accounts the mail speaks of are none of them.
    pub fn name_something_lasting(self, part: Part<'_>, names: &[&str]) -> bool {
        let mut words = part.words_of(List::Lasting, self.0);
        words.any(|word| !names.contains(&part.part(word).as_str()))
    }

    /// "The passcode of your meeting". The code may be named in another language
    /// than the event: "Passcode riunione".
    pub fn name_an_event(part: Part<'_>, names: &[&str]) -> bool {
        let mut words = part.words_of(List::Event, EVERY_LANGUAGE);
        words.any(|word| !is_app(part, word.end) && !names.contains(&part.part(word).as_str()))
    }

    /// "Somebody signed in with the code", "the code has expired".
    pub fn only_tell(self, sentence: Part<'_>) -> bool {
        TOLD.is_match_in(sentence, self.0)
    }

    /// Whether a language ties one of its own words to its own name of a code.
    fn tie(self, line: Part<'_>, word: List, tied: &Phrase) -> bool {
        each(self.0 & line.languages_with(word)).any(|language| tied.is_match_in(line, language))
    }
}

/// "The locker app".
fn is_app(text: Part<'_>, end: usize) -> bool {
    text.as_str()[end - text.start()..].starts_with(" app")
}

fn each(languages: Languages) -> impl Iterator<Item = Languages> {
    let bits = (0..Languages::BITS).map(|index| 1 << index);
    bits.filter(move |language| languages & language != 0)
}

pub(super) fn prepare() {
    for phrase in [
        &PIN,
        &OTHER,
        &OF_ANOTHER_KIND,
        &PLACE,
        &ACCESS,
        &ACCOUNT_OF,
        &PASSWORD,
        &TOLD,
    ] {
        LazyLock::force(phrase);
    }
}
