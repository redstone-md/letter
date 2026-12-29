//! The words of `words/accounts.toml`, ready for looking up.

use std::{collections::HashMap, sync::LazyLock};

use serde::Deserialize;

use super::reading::name;
use crate::domain::demand;

pub(super) static ACCOUNT_WORDS: LazyLock<AccountWords> = LazyLock::new(|| {
    let file = toml::from_str(include_str!("../../../words/accounts.toml"));
    AccountWords::build(file.expect("the word list is part of the program"))
});

/// Builds the lists before the first mail waits for them.
pub(crate) fn prepare() {
    LazyLock::force(&ACCOUNT_WORDS);
}

/// What a word calls the number beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Noun {
    Account,
    /// An account or an invoice.
    Either,
    /// Something whose number is another one each time.
    Other,
}

/// How far a word tells that last digits follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Ending {
    Certain,
    /// Only beside the name of an account.
    Near,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    ending: Vec<String>,
    near: Vec<String>,
    behind: Vec<String>,
    account: Vec<String>,
    either: Vec<String>,
    other: Vec<String>,
    number: Vec<String>,
}

pub(super) struct AccountWords {
    nouns: HashMap<String, Noun>,
    /// Ends of longer words, such as "konto" of "Girokonto".
    tails: Vec<(String, Noun)>,
    endings: HashMap<String, Ending>,
    behind: Vec<String>,
    number: Vec<String>,
}

impl AccountWords {
    fn build(file: File) -> Self {
        let sorts = [
            (file.other, Noun::Other),
            (file.either, Noun::Either),
            (file.account, Noun::Account),
        ];
        let mut nouns = HashMap::new();
        let mut tails = Vec::new();
        for (words, noun) in sorts {
            for word in words {
                match word.strip_prefix('*') {
                    Some(tail) => tails.push((demand::plain(tail), noun)),
                    None => drop(nouns.insert(demand::plain(&word), noun)),
                }
            }
        }
        let folded = |words: Vec<String>| words.into_iter().map(|word| demand::plain(&word));
        let near = folded(file.near).map(|word| (word, Ending::Near));
        let certain = folded(file.ending).map(|word| (word, Ending::Certain));
        Self {
            nouns,
            tails,
            endings: near.chain(certain).collect(),
            behind: folded(file.behind).collect(),
            number: folded(file.number).collect(),
        }
    }

    /// "il-kont" is the account in Maltese, as "Visa-Karte" is a card.
    pub fn noun(&self, word: &str) -> Option<Noun> {
        let last = || word.rsplit_once('-').and_then(|(_, last)| self.whole(last));
        self.whole(word).or_else(last)
    }

    fn whole(&self, word: &str) -> Option<Noun> {
        let word = plain(word);
        let ends_so = |(tail, _): &&(String, Noun)| word.ends_with(tail.as_str());
        let by_tail = || self.tails.iter().find(ends_so).map(|(_, noun)| *noun);
        self.nouns.get(&word).copied().or_else(by_tail)
    }

    pub fn ending(&self, word: &str) -> Option<Ending> {
        self.endings.get(&plain(word)).copied()
    }

    pub fn is_behind(&self, word: &str) -> bool {
        self.behind.contains(&plain(word))
    }

    /// Whether the word only says that a number follows: "no.", "č.", ":".
    pub fn is_number(&self, word: &str) -> bool {
        let word = plain(word);
        word.is_empty() || self.number.contains(&word)
    }
}

/// The letters of a word without accents and capitals.
pub(super) fn plain(word: &str) -> String {
    demand::plain(&name(word))
}
