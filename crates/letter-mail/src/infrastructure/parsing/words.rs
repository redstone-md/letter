//! Encoded words in headers (RFC 2047) whose character set is unknown or wrong.

use std::{borrow::Cow, sync::LazyLock};

use base64::{Engine, prelude::BASE64_STANDARD};
use mail_parser::{Charset, Encoding};
use regex::bytes::{Captures, Regex};

use super::{charset::decode, headers::MAX_JUDGED};

/// Words in a row belong together: a letter may be cut between them.
static WORDS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"=\?[^?\s]+\?[bBqQ]\?[^?\s]*\?=(?:\s+=\?[^?\s]+\?[bBqQ]\?[^?\s]*\?=)*")
        .expect("the pattern was tested")
});
static WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"=\?([^?*\s]+)(?:\*[^?\s]*)?\?([bBqQ])\?([^?\s]*)\?=")
        .expect("the pattern was tested")
});

/// The block with such words in UTF-8, borrowed when all of them are right.
pub(super) fn repaired(block: &[u8]) -> Cow<'_, [u8]> {
    WORDS.replacen(block, MAX_JUDGED, |found: &Captures<'_>| {
        in_utf8(&found[0]).unwrap_or_else(|| found[0].to_vec())
    })
}

/// `None` when the character set was right, or when there are several.
fn in_utf8(words: &[u8]) -> Option<Vec<u8>> {
    let mut label: Option<Vec<u8>> = None;
    let mut bytes = Vec::new();
    for word in WORD.captures_iter(words) {
        let named = word[1].to_ascii_lowercase();
        if label.get_or_insert_with(|| named.clone()) != &named {
            return None;
        }
        if word[2].eq_ignore_ascii_case(b"b") {
            Encoding::Base64.decode_append(&word[3], &mut bytes);
        } else {
            // A plain space at the end would be cut off.
            let spaced = word[3].split(|byte| *byte == b'_').collect::<Vec<_>>();
            let spaced = spaced.join(b"=20".as_slice());
            Encoding::QuotedPrintable.decode_append(&spaced, &mut bytes);
        }
    }
    let declared = Charset::from_label(&label?);
    let text = decode(&bytes, declared);
    if text == declared.unwrap_or_default().decode(&bytes) {
        return None;
    }
    let word = BASE64_STANDARD.encode(text.as_bytes());
    Some(format!("=?utf-8?B?{word}?=").into_bytes())
}
