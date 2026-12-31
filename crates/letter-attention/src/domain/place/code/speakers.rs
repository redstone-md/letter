//! What speaks against a code, language by language. "Врати" is a door in
//! Bulgarian and "go back" in Macedonian, so only the languages that name the
//! code are asked.

use std::sync::{LazyLock, OnceLock};

use super::words::{either, whole_words};
use crate::domain::{
    demand::{CodeWords, Packs},
    expression::Expression,
};

/// Built by the first mail that needs it, as most mail is in few languages.
struct Late {
    pattern: String,
    built: OnceLock<Expression>,
}

impl Late {
    fn new(pattern: String) -> Self {
        Self {
            pattern,
            built: OnceLock::new(),
        }
    }

    fn get(&self) -> &Expression {
        self.built.get_or_init(|| whole_words(&self.pattern))
    }

    fn is_match(&self, text: &str) -> bool {
        self.get().is_match(text)
    }
}

/// The words of one language.
pub(super) struct Speaker {
    name: Late,
    other: Late,
    of_another_kind: Late,
    place: Late,
    access: Late,
    lasting: Late,
    told: Late,
}

impl Speaker {
    fn new(words: &CodeWords) -> Self {
        // "Bestätigungscode", "Chirpline-code" as well.
        let name = either(words.code.iter().chain(&words.whole));
        let name = format!(r"\w*{name}");
        let other = either(&words.other);
        // "Order code", "Zugangscode", "code of the building".
        let tied = |word: &str| {
            format!(
                r"(?:{word}(?:[\s'-]+(?:[\w-]+\s+)?)?{name}|{name}\s+(?:[^\W\d]{{1,4}}['\s]+){{0,3}}{word})"
            )
        };
        let of_another_kind = tied(&other);
        let access = tied(&either(&words.access));
        Self {
            other: Late::new(other),
            of_another_kind: Late::new(of_another_kind),
            name: Late::new(format!("(?:{name}|pin|пин|пін)")),
            place: Late::new(either(words.pickup.iter().chain(&words.till))),
            access: Late::new(access),
            lasting: Late::new(either(&words.lasting)),
            told: Late::new(either(&words.told)),
        }
    }

    /// "Order code", "code of the building". A customer or a bank elsewhere in
    /// the sentence says nothing: people sign in there.
    pub fn names_another_kind(&self, line: &str) -> bool {
        self.of_another_kind.is_match(line)
    }

    /// "Your order", in whatever place of the line.
    pub fn mentions_another_kind(&self, line: &str) -> bool {
        self.other.is_match(line)
    }

    /// A locker or a till, where a code is shown some day. People sign in to "the
    /// locker app".
    pub fn names_a_place(&self, text: &str) -> bool {
        let mut places = self.place.get().find_iter(text);
        places.any(|place| !text[place.end()..].starts_with(" app"))
    }

    /// "Access code", which opens a door or a network more often than an account.
    pub fn names_access(&self, line: &str) -> bool {
        self.access.is_match(line)
    }

    /// A stay, a meeting, a licence: their codes are good for days.
    pub fn names_something_lasting(&self, text: &str) -> bool {
        self.lasting.is_match(text)
    }

    /// "Somebody signed in with the code", "the code has expired".
    pub fn only_tells(&self, sentence: &str) -> bool {
        self.told.is_match(sentence)
    }
}

static SPEAKERS: LazyLock<Vec<Speaker>> = LazyLock::new(|| {
    let packs = Packs::shared();
    let heads = packs.heads();
    heads.map(|(_, head)| Speaker::new(&head.code)).collect()
});

/// The languages that name a code in this text. "Code" is one in five of them.
pub(super) fn of(text: &str) -> Vec<&'static Speaker> {
    let all = SPEAKERS.iter();
    all.filter(|speaker| speaker.name.is_match(text)).collect()
}
