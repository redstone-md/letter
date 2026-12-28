//! Ranges of messages that are listed, interrupted and continued.

use std::{collections::BTreeMap, ops::RangeInclusive};

/// Seen and flagged state by UID, as far as a folder has been listed.
pub(crate) type FlagsByUid = BTreeMap<u32, (bool, bool)>;

/// Positions of `size` messages at a time, newest first.
pub(crate) fn windows(count: u32, size: u32) -> impl Iterator<Item = RangeInclusive<u32>> {
    let size = size.max(1);
    let mut end = count;
    std::iter::from_fn(move || {
        if end == 0 {
            return None;
        }
        let start = end.saturating_sub(size) + 1;
        let window = start..=end;
        end = start - 1;
        Some(window)
    })
}

/// What a listing says about the messages that are stored.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Comparison {
    /// On the server, not here. In ascending order.
    pub missing: Vec<u32>,
    /// Here, and within the listed range; the server may have dropped them.
    pub known: Vec<u32>,
}

impl Comparison {
    /// `known` is sorted. UIDs below the listing are left alone, unless it
    /// reaches down to the first message.
    pub fn of(listed: &FlagsByUid, known: &[u32], is_whole: bool) -> Self {
        let lowest = if is_whole {
            0
        } else {
            listed.keys().next().copied().unwrap_or(u32::MAX)
        };
        Self {
            missing: listed
                .keys()
                .filter(|uid| known.binary_search(uid).is_err())
                .copied()
                .collect(),
            known: known[known.partition_point(|uid| *uid < lowest)..].to_vec(),
        }
    }
}

/// Writes UIDs as an IMAP sequence set, folding runs: `1:4,9`.
pub(crate) fn uid_set(uids: &[u32]) -> String {
    let mut sorted = uids.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    sorted
        .chunk_by(|left, right| left + 1 == *right)
        .map(|run| match run {
            [only] => only.to_string(),
            [first, .., last] => format!("{first}:{last}"),
            [] => String::new(),
        })
        .collect::<Vec<_>>()
        .join(",")
}
