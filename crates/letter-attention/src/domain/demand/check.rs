//! What an author did wrong in the files of a language.

use std::{collections::BTreeSet, fmt};

use super::{
    elision::parts,
    fold::plain,
    head::{Head, Trust},
    pack::PackFile,
    topic::Topic,
};
use crate::model::language::Language;

/// Fewer frequent words do not recognise a language.
const FEWEST_COMMON: usize = 150;
/// Longer beginnings and endings are not looked up.
const LONGEST: usize = 62;
/// Simple lists that every full pack needs.
const NEEDED: [&str; 14] = [
    "no", "helper", "small", "this", "into", "cause", "ago", "at", "minute", "hour", "day", "week",
    "month", "working",
];

/// A mistake that no parser sees.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mistake {
    MissingTopic(Topic),
    MissingList(&'static str),
    /// A list with a fixed number of entries has another one.
    WrongCount {
        list: &'static str,
        expected: usize,
        found: usize,
    },
    /// Single words are asked one at a time, so two never fit.
    SeveralWords {
        list: &'static str,
        entry: String,
    },
    TooLong(String),
    UnknownEndings {
        list: &'static str,
        entry: String,
    },
    UnusedSet(String),
    /// Two entries mean the same words.
    Twice {
        list: String,
        entry: String,
    },
    /// A letter that `letters` does not name: a slip of the keyboard, or
    /// `letters` is not complete.
    StrangeLetter {
        letter: char,
        word: String,
    },
    FewCommonWords(usize),
    /// The language is its own twin or relative.
    OwnRelative,
}

impl fmt::Display for Mistake {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingTopic(topic) => {
                write!(out, "[words] a full pack needs phrases for {topic:?}")
            }
            Self::MissingList(list) => write!(out, "[tokens] a full pack needs {list}"),
            Self::WrongCount {
                list,
                expected,
                found,
            } => write!(
                out,
                "[tokens] {list} has {found} entries instead of {expected}"
            ),
            Self::SeveralWords { list, entry } => write!(
                out,
                "[tokens] {list}: {entry:?} is more than one word and never found"
            ),
            Self::TooLong(entry) => write!(out, "{entry:?} is too long"),
            Self::UnknownEndings { list, entry } => {
                write!(out, "[tokens] {list}: {entry:?} names no list of [endings]")
            }
            Self::UnusedSet(name) => write!(out, "[sets] nothing uses {name:?}"),
            Self::Twice { list, entry } => write!(out, "{list}: {entry:?} stands there twice"),
            Self::StrangeLetter { letter, word } => write!(
                out,
                "language.toml: `letters` has no {letter:?}, which stands in {word:?}"
            ),
            Self::FewCommonWords(found) => write!(
                out,
                "language.toml: `common` has {found} words, {FEWEST_COMMON} are needed"
            ),
            Self::OwnRelative => {
                write!(out, "language.toml: a language is no relative of itself")
            }
        }
    }
}

/// Everything wrong with one language, apart from what its parser reports.
pub fn check(language: Language, head: &Head, file: &PackFile) -> Vec<Mistake> {
    let mut mistakes = Vec::new();
    check_head(language, head, &mut mistakes);
    if head.trust == Trust::Full {
        let topics = Topic::ALL.iter().copied();
        let missing = topics.filter(|topic| {
            !topic.is_optional() && file.words.get(topic).is_none_or(Vec::is_empty)
        });
        mistakes.extend(missing.map(Mistake::MissingTopic));
    }
    check_tokens(head, file, &mut mistakes);
    check_phrases(file, &mut mistakes);
    check_letters(head, file, &mut mistakes);
    mistakes
}

fn check_head(language: Language, head: &Head, mistakes: &mut Vec<Mistake>) {
    if head.common.len() < FEWEST_COMMON {
        mistakes.push(Mistake::FewCommonWords(head.common.len()));
    }
    if head.twins.contains(&language) || head.relatives.contains(&language) {
        mistakes.push(Mistake::OwnRelative);
    }
    let lists = [
        ("language.toml, common", &head.common),
        ("language.toml, mail", &head.mail),
        ("language.toml, answers", &head.answers),
    ];
    for (list, words) in lists {
        twice(list, words.iter().map(|word| word.to_lowercase()), mistakes);
    }
}

fn check_tokens(head: &Head, file: &PackFile, mistakes: &mut Vec<Mistake>) {
    let is_full = head.trust == Trust::Full;
    for (list, entries) in file.tokens.lists() {
        let expected = match list {
            "weekdays" => Some(7),
            "months" | "hours" => Some(12),
            "numbers" => Some(10),
            _ => None,
        };
        let is_needed = is_full && list != "hours";
        if let Some(expected) = expected.filter(|_| is_needed || !entries.is_empty())
            && entries.len() != expected
        {
            mistakes.push(Mistake::WrongCount {
                list,
                expected,
                found: entries.len(),
            });
        }
        if is_full && NEEDED.contains(&list) && entries.is_empty() {
            mistakes.push(Mistake::MissingList(list));
        }
        for entry in entries.iter().flat_map(|entry| entry.split('|')) {
            if let Some((_, name)) = entry.split_once('<')
                && !file.endings.contains_key(name.trim_end_matches('>'))
            {
                mistakes.push(Mistake::UnknownEndings {
                    list,
                    entry: entry.to_owned(),
                });
            }
            let word = entry.trim_matches('*');
            if word.contains([' ', '-']) || parts(word).count() != 1 {
                mistakes.push(Mistake::SeveralWords {
                    list,
                    entry: entry.to_owned(),
                });
            }
            if plain(word).len() > LONGEST {
                mistakes.push(Mistake::TooLong(entry.to_owned()));
            }
        }
        if expected.is_none() {
            let entries = entries.iter().map(|entry| same(entry));
            twice(&format!("[tokens] {list}"), entries, mistakes);
        }
    }
}

fn check_phrases(file: &PackFile, mistakes: &mut Vec<Mistake>) {
    let written = || file.words.values().chain(file.sets.values()).flatten();
    for name in file.sets.keys() {
        let mention = format!("{{{name}}}");
        if !written().any(|phrase| phrase.contains(&mention)) {
            mistakes.push(Mistake::UnusedSet(name.clone()));
        }
    }
    for (topic, phrases) in &file.words {
        let entries = phrases.iter().map(|phrase| same(phrase));
        twice(&format!("[words] {topic:?}"), entries, mistakes);
    }
    for (name, entries) in &file.sets {
        let entries = entries.iter().map(|entry| same(entry));
        twice(&format!("[sets] {name}"), entries, mistakes);
    }
    let words =
        written().flat_map(|phrase| phrase.split(|sign: char| " ()|?{}<>~-$".contains(sign)));
    let long = words.filter(|word| plain(word).len() > LONGEST);
    mistakes.extend(long.map(|word| Mistake::TooLong(word.to_owned())));
}

/// Shown once for each letter.
fn check_letters(head: &Head, file: &PackFile, mistakes: &mut Vec<Mistake>) {
    let mut known: BTreeSet<char> = head.letters.chars().collect();
    let tokens = file.tokens.lists();
    let entries = tokens.iter().flat_map(|(_, entries)| entries.iter());
    let phrases = file.words.values().chain(file.sets.values()).flatten();
    let heads = head.common.iter().chain(&head.mail).chain(&head.answers);
    for text in heads.chain(phrases).chain(entries) {
        for word in text.split(|sign: char| " ()|?*{}<>~-$".contains(sign)) {
            for letter in word.to_lowercase().chars() {
                let is_strange = !letter.is_ascii() && letter.is_alphabetic();
                if is_strange && known.insert(letter) {
                    mistakes.push(Mistake::StrangeLetter {
                        letter,
                        word: word.to_owned(),
                    });
                }
            }
        }
    }
}

/// Entries that differ only in what the comparison ignores.
fn same(entry: &str) -> String {
    plain(entry)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn twice(list: &str, entries: impl Iterator<Item = String>, mistakes: &mut Vec<Mistake>) {
    let mut known = BTreeSet::new();
    for entry in entries {
        if !known.insert(entry.clone()) {
            mistakes.push(Mistake::Twice {
                list: list.to_owned(),
                entry,
            });
        }
    }
}
