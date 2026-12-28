//! Links and picture addresses in a form that fits a list.

use std::collections::HashSet;

use letter_core::{Link, MessageKey};

use super::{reading::MAX_LINE, tidy::one_line};

const STARTS: &[&str] = &["https://", "http://", "www."];
const MAX_LABEL: usize = 300;
const MAX_LINKS: usize = 2000;
/// A picture inside the page is named by its content, not repeated.
const MAX_DATA: usize = 256;

/// The words of a link on one line.
pub(super) fn label(words: &str) -> String {
    let words = &words[..words.floor_char_boundary(MAX_LINE)];
    let mut label = one_line(words);
    label.truncate(label.floor_char_boundary(MAX_LABEL));
    label
}

/// Keeps an address as it is unless it holds the data itself.
pub(super) fn shortened(address: &str) -> String {
    let is_data = address
        .get(..5)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("data:"));
    if is_data && address.len() > MAX_DATA {
        let kind = address.split([',', ';']).next().unwrap_or_default();
        let kind = &kind[..kind.floor_char_boundary(MAX_DATA)];
        return format!("{kind};{}", MessageKey::digest(address.as_bytes()));
    }
    address[..address.floor_char_boundary(MAX_LINE)].to_owned()
}

/// Adds the addresses that stand in the text itself, which readers turn into
/// links. Returns false when there were too many.
pub(super) fn add_written(text: &str, links: &mut Vec<Link>) -> bool {
    let known: HashSet<String> = links
        .iter()
        .flat_map(|link| [link.target.clone(), link.label.clone()])
        .collect();
    for word in text.split(|sign: char| sign.is_whitespace() || "<>\"«»".contains(sign)) {
        let Some(start) = STARTS.iter().filter_map(|start| word.find(start)).min() else {
            continue;
        };
        let target = without_punctuation(&word[start..]);
        if STARTS.contains(&target) || known.contains(target) {
            continue;
        }
        if links.len() >= MAX_LINKS {
            return false;
        }
        links.push(Link {
            target: shortened(target),
            label: label(target),
        });
    }
    true
}

fn without_punctuation(address: &str) -> &str {
    // A bracket belongs to the address only together with its partner.
    let has_bracket = address.contains(['(', '[']);
    address.trim_end_matches(|sign: char| {
        ".,;:!?'*”“".contains(sign) || (!has_bracket && [')', ']'].contains(&sign))
    })
}
