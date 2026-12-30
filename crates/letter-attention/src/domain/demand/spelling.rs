//! Other ways to write the words of a pack: "ueberfaellig" for "überfällig",
//! Serbian in Cyrillic letters, "bhille" for the Irish "bille".

use std::collections::BTreeMap;

use serde::Deserialize;

use super::fold::plain;

/// More ways than this for one word come from a mistake in the pack.
const MOST_WAYS: usize = 24;

/// The tables of a pack that give its words further forms.
#[derive(Debug, Default, Deserialize)]
#[serde(transparent)]
pub struct Spelling {
    /// Each table is one way of writing: what stands left is written as it
    /// stands right, everywhere in the word.
    ways: BTreeMap<String, BTreeMap<String, String>>,
}

/// What the first letters of a word may turn into.
#[derive(Debug, Default, Deserialize)]
#[serde(transparent)]
pub struct Initials(BTreeMap<String, Vec<String>>);

impl Spelling {
    /// The further plain forms of `word`, which is written as in the pack.
    /// `begins` says whether its first letters are those of a real word.
    pub fn forms(&self, initials: &Initials, word: &str, begins: bool) -> Vec<String> {
        if self.ways.is_empty() && (initials.0.is_empty() || !begins) {
            return Vec::new();
        }
        let word = word.to_lowercase();
        let mut written = vec![word.clone()];
        written.extend(self.ways.values().map(|way| rewrite(&word, way)));
        if begins {
            let changed: Vec<String> = written.iter().flat_map(|word| initials.of(word)).collect();
            written.extend(changed);
        }
        let own = plain(&word);
        let mut forms: Vec<String> = written.iter().map(|word| plain(word)).collect();
        forms.retain(|form| *form != own && !form.is_empty());
        forms.sort_unstable();
        forms.dedup();
        forms.truncate(MOST_WAYS);
        forms
    }
}

impl Initials {
    fn of(&self, word: &str) -> Vec<String> {
        let longest = self
            .0
            .iter()
            .filter(|(first, _)| word.starts_with(first.as_str()))
            .max_by_key(|(first, _)| first.len());
        longest.map_or_else(Vec::new, |(first, others)| {
            let rest = &word[first.len()..];
            others
                .iter()
                .map(|other| format!("{other}{rest}"))
                .collect()
        })
    }
}

/// Replaces the longest known letters at every place: "lj" before "l".
fn rewrite(word: &str, way: &BTreeMap<String, String>) -> String {
    let mut written = String::with_capacity(word.len());
    let mut rest = word;
    while let Some(sign) = rest.chars().next() {
        let known = way
            .iter()
            .filter(|(from, _)| !from.is_empty() && rest.starts_with(from.as_str()))
            .max_by_key(|(from, _)| from.len());
        rest = if let Some((from, to)) = known {
            written.push_str(to);
            &rest[from.len()..]
        } else {
            written.push(sign);
            &rest[sign.len_utf8()..]
        };
    }
    written
}
