use std::collections::HashSet;

use letter_attention::UnclearGroup;

use crate::{
    session::attention_state::{UnclearEntry, UnclearRow},
    shared::plural::plural,
};

/// Who stands behind a line of Unclear, and what holds several mails together:
/// "Host Nord", "12 different notices, seen for the first time".
pub fn group_words(entry: &UnclearEntry) -> Option<(String, String)> {
    let group = entry.group.as_ref()?;
    let count = entry.rows.len() as u64;
    let who = entry.rows.first().map(|row| row.who.clone())?;
    let key = match group {
        UnclearGroup::Text(_) => "group.text",
        UnclearGroup::FirstSeen(_) => "group.first_seen",
        UnclearGroup::UnconfirmedUrgent => "group.unconfirmed",
        UnclearGroup::UrgentBulk => "group.urgent_bulk",
        UnclearGroup::BulkMail => "group.bulk",
        UnclearGroup::NewPeople => "group.people",
        UnclearGroup::NewServices => "group.services",
    };
    let is_of_one = matches!(group, UnclearGroup::Text(_) | UnclearGroup::FirstSeen(_));
    let who = if is_of_one { who } else { names(entry) };
    let words = match group {
        UnclearGroup::FirstSeen(_) => {
            let kinds = kinds(entry);
            let words = plural(key, kinds);
            if kinds < count {
                format!("{words}, {}", plural("group.messages", count))
            } else {
                words
            }
        }
        _ => plural(key, count),
    };
    Some((who, words))
}

/// Notices whose subjects differ only in a number are of one kind.
fn kinds(entry: &UnclearEntry) -> u64 {
    let plain = |row: &UnclearRow| {
        let letters = row.subject.chars().filter(|sign| !sign.is_ascii_digit());
        letters.collect::<String>()
    };
    entry.rows.iter().map(plain).collect::<HashSet<_>>().len() as u64
}

/// The first names of a group of different senders.
fn names(entry: &UnclearEntry) -> String {
    let mut names: Vec<&str> = Vec::new();
    for row in &entry.rows {
        if !names.contains(&row.who.as_str()) {
            names.push(&row.who);
        }
        if names.len() == 3 {
            break;
        }
    }
    names.join(", ")
}
