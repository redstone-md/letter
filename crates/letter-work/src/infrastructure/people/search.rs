//! The text that the completion looks into, and what it looks for.
//!
//! Every beginning that counts stands behind a mark, so that one `instr` finds
//! it: a space before the words of the name and the address as written, `@`
//! before the domain, `~` before the plain Latin spellings of a word.

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use super::spelling::{is_apostrophe, latin};

/// Limits for names and input that nobody typed by hand.
const MOST_WORDS: usize = 12;
const MOST_BEGINNINGS: usize = 8;
const LONGEST_WORD: usize = 254;
/// One letter would bring everybody at a large provider.
const SHORTEST_DOMAIN: usize = 3;

pub(super) fn searchable(names: &[&str], email: &str) -> String {
    let mut found = Vec::new();
    for word in names.iter().flat_map(|name| words(name).take(MOST_WORDS)) {
        found.extend(beginnings(&fold(word)).map(|part| format!(" {part}")));
        for part in
            word.split(|c: char| !(c.is_alphanumeric() || is_combining_mark(c) || is_apostrophe(c)))
        {
            let spellings = latin(part).into_iter();
            found.extend(spellings.map(|spelling| format!("~{}", fold(&spelling))));
        }
    }
    let email = fold(email);
    let domain = email.rfind('@').unwrap_or(email.len());
    let of_address = beginnings(&email).filter(|part| email.len() - part.len() < domain);
    found.extend(of_address.map(|part| format!(" {part}")));
    let mut seen = std::collections::HashSet::new();
    found.retain(|entry| seen.insert(entry.clone()));
    found.concat()
}

/// What was typed: each word has to be found in one of its ways.
pub(super) struct Wanted {
    pub words: Vec<Vec<String>>,
}

impl Wanted {
    /// `None` when there is nothing to look for yet.
    pub fn typed(typed: &str) -> Option<Self> {
        let words: Vec<_> = words(typed).filter_map(ways).take(MOST_WORDS).collect();
        (!words.is_empty()).then_some(Self { words })
    }
}

fn ways(word: &str) -> Option<Vec<String>> {
    let word = word.trim_start_matches(|c: char| !c.is_alphanumeric() && c != '@');
    let folded = fold(word);
    if folded.is_empty() {
        return None;
    }
    if folded.starts_with('@') {
        return Some(vec![folded]);
    }
    let mut ways = vec![format!(" {folded}"), format!("~{folded}")];
    if folded.chars().count() >= SHORTEST_DOMAIN {
        ways.push(format!("@{folded}"));
    }
    // Against words as written only: between two Cyrillic names the letters
    // themselves decide.
    ways.extend(latin(word).iter().map(|spelling| format!(" {spelling}")));
    Some(ways)
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c.is_whitespace() || matches!(c, '~' | '<' | '>' | '"' | ',' | ';'))
        .filter(|word| !word.is_empty())
        .map(|word| {
            word.char_indices()
                .nth(LONGEST_WORD)
                .map_or(word, |(end, _)| &word[..end])
        })
}

/// The word from each of its parts on: "anna-marie" and "marie".
fn beginnings(word: &str) -> impl Iterator<Item = &str> {
    let mut is_inside = false;
    word.char_indices()
        .filter(move |(_, c)| {
            let begins = c.is_alphanumeric() && !is_inside;
            is_inside = c.is_alphanumeric();
            begins
        })
        .take(MOST_BEGINNINGS)
        .map(|(start, _)| &word[start..])
}

/// Lowercase without accents.
fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for letter in text
        .to_lowercase()
        .nfkd()
        .filter(|c| !is_combining_mark(*c))
    {
        // Letters that Unicode does not take apart.
        match letter {
            'ł' => folded.push('l'),
            'ø' => folded.push('o'),
            'đ' | 'ð' => folded.push('d'),
            'ı' => folded.push('i'),
            'ß' => folded.push_str("ss"),
            'æ' => folded.push_str("ae"),
            'œ' => folded.push_str("oe"),
            'þ' => folded.push_str("th"),
            other if is_apostrophe(other) => folded.push('\''),
            // The compatibility form of some signs holds spaces.
            other if other.is_whitespace() => {}
            other => folded.push(other),
        }
    }
    folded
}
