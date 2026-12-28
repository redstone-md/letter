//! The user's own servers, addresses and domains in a text.

use std::{collections::HashMap, net::IpAddr, ops::Range};

use crate::model::parties::{ObjectKind, OwnObject};

/// The user's objects, ready to be looked up word by word.
pub struct ObjectIndex<'a> {
    by_name: HashMap<String, &'a OwnObject>,
}

impl<'a> ObjectIndex<'a> {
    pub fn new(objects: &'a [OwnObject]) -> Self {
        let named = objects
            .iter()
            .filter(|object| !object.value.trim().is_empty())
            .map(|object| (canonical(object.value.trim()), object));
        Self {
            by_name: named.collect(),
        }
    }

    /// Each object once, at its first place.
    pub fn find(&self, pieces: &[(usize, &str)]) -> Vec<(&'a OwnObject, Range<usize>)> {
        let mut found: Vec<(&OwnObject, Range<usize>)> = Vec::new();
        if self.by_name.is_empty() {
            return found;
        }
        for (offset, piece) in pieces {
            for (start, word, is_mail) in names(piece) {
                let Some(object) = self.look_up(word, is_mail) else {
                    continue;
                };
                if !found.iter().any(|(known, _)| *known == object) {
                    let start = offset + start;
                    found.push((object, start..start + word.len()));
                }
            }
        }
        found
    }

    /// The domain of a mail address does not count: the user's own address
    /// stands at the foot of every newsletter.
    fn look_up(&self, word: &str, is_mail: bool) -> Option<&'a OwnObject> {
        if is_mail {
            return None;
        }
        let name = canonical(word);
        if let Some(object) = self.by_name.get(&name) {
            return Some(object);
        }
        let without_port = name.split(':').next().unwrap_or_default();
        if let Some(object) = self.by_name.get(without_port) {
            return Some(object);
        }
        let host = without_port.split('.').next().unwrap_or_default();
        let is_kind = |kind| move |object: &&&OwnObject| object.kind == kind;
        let by_host = self.by_name.get(host).filter(is_kind(ObjectKind::Host));
        by_host.copied().or_else(|| {
            without_port
                .match_indices('.')
                .filter_map(|(dot, _)| self.by_name.get(&without_port[dot + 1..]))
                .find(is_kind(ObjectKind::Domain))
                .copied()
        })
    }
}

/// One spelling for an address and a name: `192[.]0[.]2[.]14` is written that
/// way so that nobody follows it.
fn canonical(word: &str) -> String {
    let plain = word
        .to_lowercase()
        .replace("[.]", ".")
        .replace("[:]", ":")
        .replace(['[', ']'], "");
    let plain = plain.trim_end_matches('.');
    plain
        .parse::<IpAddr>()
        .map_or_else(|_| plain.to_owned(), |address| address.to_string())
}

/// Words that may be a host or an address, whether the host of a mail
/// address, and where they start.
fn names(piece: &str) -> impl Iterator<Item = (usize, &str, bool)> {
    let is_inner = |sign: char| sign.is_alphanumeric() || ".-_:[]".contains(sign);
    let mut at = 0;
    std::iter::from_fn(move || {
        let start = at + piece[at..].find(is_inner)?;
        let end = piece[start..]
            .find(|sign| !is_inner(sign))
            .map_or(piece.len(), |length| start + length);
        at = end;
        let word = piece[start..end].trim_start_matches(['.', '-', '[', ']', '_']);
        let start = end - word.len();
        let word = word.trim_end_matches(['.', '-', ':', '[', ']', '_']);
        Some((start, word, piece[..start].ends_with('@')))
    })
}
