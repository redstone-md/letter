//! Between the text of the protocol and values.

use async_imap::types::{Fetch, Flag};

/// The library reports refusals as `code: …, info: Some("[CODE] text")`.
/// Users need the text alone.
pub(super) fn server_message(reason: &str) -> String {
    let text = reason
        .split_once("Some(\"")
        .and_then(|(_, rest)| rest.rsplit_once("\")"))
        .map_or(reason, |(text, _)| text);
    match text.strip_prefix('[').and_then(|rest| rest.split_once(']')) {
        Some((_code, text)) => text.trim().to_owned(),
        None => text.to_owned(),
    }
}

pub(super) fn flags_of(message: &Fetch) -> (bool, bool) {
    message
        .flags()
        .fold((false, false), |(seen, flagged), flag| {
            (seen || flag == Flag::Seen, flagged || flag == Flag::Flagged)
        })
}

/// Writes UIDs as an IMAP sequence set, folding runs: `1:4,9`.
pub(super) fn uid_set(uids: &[u32]) -> String {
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
