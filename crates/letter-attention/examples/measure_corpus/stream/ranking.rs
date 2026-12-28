//! Puts the causes of many mails in an order.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use super::{board::RowKey, play::Entry};

/// A mail with the stream it is from.
pub type Found<'a> = (&'a str, &'a Entry);

#[derive(Default)]
pub struct Rank<'a> {
    pub name: String,
    pub mails: Vec<Found<'a>>,
    /// Mails that nothing else holds back.
    pub sole: usize,
    /// Rows on the days on which one of the mails came into them.
    pub rows: usize,
    /// Mails that are free when this cause and all before it are gone.
    pub freed: usize,
}

/// Every cause, the one with the most mails first.
pub fn causes<'a>(mails: &[Found<'a>]) -> Vec<Rank<'a>> {
    let mut ranks: HashMap<&str, Rank<'a>> = HashMap::new();
    for (stream, entry) in mails {
        for cause in &entry.causes {
            let rank = ranks.entry(&cause.name).or_default();
            rank.name.clone_from(&cause.name);
            rank.mails.push((stream, entry));
            rank.sole += usize::from(entry.causes.len() == 1);
        }
    }
    let mut ranks: Vec<_> = ranks.into_values().collect();
    ranks.sort_by(|one, other| {
        let count = other.mails.len().cmp(&one.mails.len());
        count.then_with(|| one.name.cmp(&other.name))
    });
    let mut gone = HashSet::new();
    for rank in &mut ranks {
        gone.insert(rank.name.clone());
        rank.rows = rows(&rank.mails);
        let is_free = |entry: &Entry| entry.causes.iter().all(|cause| gone.contains(&cause.name));
        rank.freed = mails.iter().filter(|(_, entry)| is_free(entry)).count();
    }
    ranks
}

/// Rows with something new, counted once a day. Rows of cases have no key and
/// count as one for each mail.
pub fn rows(mails: &[Found<'_>]) -> usize {
    let keyed: HashSet<(&str, usize, &RowKey)> = mails
        .iter()
        .filter_map(|(stream, entry)| Some((*stream, entry.day, entry.row.as_ref()?)))
        .collect();
    keyed.len() + mails.iter().filter(|(_, it)| it.row.is_none()).count()
}

/// The words behind the causes, with every number made the same.
pub struct Phrase<'a> {
    pub cause: &'a str,
    pub words: String,
    pub mails: Vec<Found<'a>>,
}

pub fn phrases<'a>(mails: &[Found<'a>]) -> Vec<Phrase<'a>> {
    let mut phrases: BTreeMap<(&str, String), Vec<Found<'a>>> = BTreeMap::new();
    for (stream, entry) in mails {
        for cause in &entry.causes {
            if let Some(words) = &cause.words {
                let key = (cause.name.as_str(), without_numbers(words));
                phrases.entry(key).or_default().push((stream, entry));
            }
        }
    }
    let phrases = phrases.into_iter().map(|((cause, words), mails)| Phrase {
        cause,
        words,
        mails,
    });
    let mut phrases: Vec<_> = phrases.collect();
    phrases.sort_by_key(|phrase| std::cmp::Reverse(phrase.mails.len()));
    phrases
}

/// Mails with one key together, the largest group first.
pub fn groups<'a>(
    mails: &[Found<'a>],
    key: impl Fn(&Found<'a>) -> String,
) -> Vec<(String, Vec<Found<'a>>)> {
    let mut groups: BTreeMap<String, Vec<Found<'a>>> = BTreeMap::new();
    for mail in mails {
        groups.entry(key(mail)).or_default().push(*mail);
    }
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by_key(|(_, mails)| std::cmp::Reverse(mails.len()));
    groups
}

pub fn different_rows(mails: &[Found<'_>]) -> usize {
    let rows = mails.iter().filter_map(|(_, entry)| entry.row.as_ref());
    rows.collect::<HashSet<_>>().len()
}

/// Up to `most` mails of half A, each of another pattern.
pub fn examples<'a>(mails: &[Found<'a>], most: usize) -> Vec<Found<'a>> {
    let mut seen = BTreeSet::new();
    let shown = mails.iter().filter(|(_, entry)| entry.may_be_shown);
    let different = shown.filter(|(stream, entry)| seen.insert((*stream, &entry.template)));
    different.take(most).copied().collect()
}

fn without_numbers(words: &str) -> String {
    let mut masked = String::with_capacity(words.len());
    for letter in words.chars() {
        if !letter.is_numeric() {
            masked.push(letter);
        } else if !masked.ends_with('#') {
            masked.push('#');
        }
    }
    masked
}
