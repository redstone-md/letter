//! The date of a message that goes out later than it was written.

use std::ops::Range;

use chrono::{DateTime, Utc};

const NAME: &[u8] = b"date:";

/// The same message with another date. Everything else keeps its bytes.
pub(crate) fn redated(raw: &[u8], at: DateTime<Utc>) -> Vec<u8> {
    let Some(line) = date_line(raw) else {
        return raw.to_vec();
    };
    let date = at.format("Date: %a, %d %b %Y %H:%M:%S +0000");
    let mut message = Vec::with_capacity(raw.len());
    message.extend_from_slice(&raw[..line.start]);
    message.extend_from_slice(date.to_string().as_bytes());
    message.extend_from_slice(&raw[line.end..]);
    message
}

/// Where the line stands, without its end. The program writes it unfolded.
fn date_line(raw: &[u8]) -> Option<Range<usize>> {
    let mut start = 0;
    for line in raw.split_inclusive(|byte| *byte == b'\n') {
        let words = line.trim_ascii_end();
        if words.is_empty() {
            return None;
        }
        let name = words.get(..NAME.len());
        if name.is_some_and(|name| name.eq_ignore_ascii_case(NAME)) {
            return Some(start..start + words.len());
        }
        start += line.len();
    }
    None
}
