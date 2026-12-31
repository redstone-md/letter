//! What speaks against a code, language by language. "Врати" is a door in
//! Bulgarian and "go back" in Macedonian, so only the languages that name the
//! code are asked.

use std::sync::LazyLock;

use super::whole_words;
use crate::domain::wording::{EVERY_LANGUAGE, Languages, List, Part, Phrase};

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
static LASTING: LazyLock<Phrase> = LazyLock::new(|| whole_words(List::Lasting));
static TOLD: LazyLock<Phrase> = LazyLock::new(|| whole_words(List::Told));

/// The languages that name a code in a text. "Code" is one in five of them.
#[derive(Clone, Copy)]
pub(super) struct Speakers(Languages);

impl Speakers {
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
        let is_place = |end| !text.as_str()[end - text.start()..].starts_with(" app");
        each(self.0 & text.languages_of(List::Place)).any(|language| {
            let mut places = PLACE.find_iter_in(text, language);
            places.any(|place| is_place(place.range().end))
        })
    }

    /// "Access code", which opens a door or a network more often than an account.
    pub fn name_access(self, line: Part<'_>) -> bool {
        self.tie(line, List::Access, &ACCESS)
    }

    /// A stay, a meeting, a licence: their codes are good for days.
    pub fn name_something_lasting(self, text: Part<'_>) -> bool {
        LASTING.is_match_in(text, self.0)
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
        &LASTING,
        &TOLD,
    ] {
        LazyLock::force(phrase);
    }
}
