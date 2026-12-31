//! The first text of a message, without its attachments and its middle.

use async_imap::imap_proto::BodyStructure;

/// The beginning of a text says what the mail is about.
pub(super) const HEAD_BYTES: u32 = 8 * 1024;
/// The end often holds the date and the way to answer.
pub(super) const TAIL_BYTES: u32 = 4 * 1024;

/// A line of this length without a space or a sign is encoded data.
const BASE64_LINE: usize = 60;

/// Containers inside containers are followed to this depth.
const MAX_DEPTH: usize = 16;

/// Where the first text of a message stands.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct TextPart {
    /// The number of the part, such as `1.2`.
    pub path: String,
    /// Its size as it is encoded.
    pub size: u32,
}

impl TextPart {
    /// `None` when the message has no text outside of attached files.
    pub fn first(structure: &BodyStructure<'_>) -> Option<Self> {
        match structure {
            BodyStructure::Multipart { .. } => Self::below(structure, "", 0),
            single => Self::at(single, "1".to_owned()),
        }
    }

    fn below(structure: &BodyStructure<'_>, prefix: &str, depth: usize) -> Option<Self> {
        let BodyStructure::Multipart { bodies, .. } = structure else {
            return None;
        };
        if depth > MAX_DEPTH {
            return None;
        }
        bodies.iter().zip(1_u32..).find_map(|(body, number)| {
            let path = format!("{prefix}{number}");
            match body {
                BodyStructure::Multipart { .. } => {
                    Self::below(body, &format!("{path}."), depth + 1)
                }
                single => Self::at(single, path),
            }
        })
    }

    fn at(structure: &BodyStructure<'_>, path: String) -> Option<Self> {
        let BodyStructure::Text { common, other, .. } = structure else {
            return None;
        };
        let is_file = common
            .disposition
            .as_ref()
            .is_some_and(|disposition| disposition.ty.eq_ignore_ascii_case("attachment"));
        (!is_file).then_some(Self {
            path,
            size: other.octets,
        })
    }

    pub fn is_short(&self) -> bool {
        self.size <= HEAD_BYTES + TAIL_BYTES
    }

    /// The items that bring the header, the beginning and the end of the part.
    pub fn query(&self) -> String {
        let path = &self.path;
        if self.is_short() {
            let all = HEAD_BYTES + TAIL_BYTES;
            return format!("(UID BODY.PEEK[{path}.MIME] BODY.PEEK[{path}]<0.{all}>)");
        }
        let end = self.size - TAIL_BYTES;
        format!(
            "(UID BODY.PEEK[{path}.MIME] BODY.PEEK[{path}]<0.{HEAD_BYTES}> \
             BODY.PEEK[{path}]<{end}.{TAIL_BYTES}>)"
        )
    }
}

/// The bytes of a part as far as they were read.
#[derive(Debug, Default, Clone)]
pub(super) struct PartBytes {
    pub mime: Vec<u8>,
    pub head: Vec<u8>,
    pub tail: Vec<u8>,
}

/// Builds the readable message that `RemoteMessage::raw` describes.
pub(super) fn assemble(header: &[u8], part: Option<&PartBytes>) -> Vec<u8> {
    let (content, rest) = split_header(header);
    let mut raw = rest;
    if let Some(part) = part {
        let mime = part.mime.trim_ascii();
        // Of a message with a single part, some servers give no part header:
        // it is the one of the message.
        if mime.is_empty() {
            raw.extend_from_slice(&content);
        } else {
            raw.extend_from_slice(mime);
            raw.extend_from_slice(b"\r\n");
        }
    }
    raw.extend_from_slice(b"\r\n");
    if let Some(part) = part {
        if part.tail.is_empty() {
            raw.extend_from_slice(&part.head);
        } else {
            raw.extend_from_slice(until_last_line_end(&part.head));
            if !is_in_odd_groups(&part.head) {
                raw.extend_from_slice(after_first_line_end(&part.tail));
            }
        }
    }
    raw
}

/// Separates the `Content-…` lines from the others, with their continuations.
fn split_header(header: &[u8]) -> (Vec<u8>, Vec<u8>) {
    const NAME: &[u8] = b"content-";
    let (mut content, mut rest) = (Vec::new(), Vec::new());
    let mut is_content = false;
    for line in header.split_inclusive(|byte| *byte == b'\n') {
        if line.trim_ascii().is_empty() {
            continue;
        }
        if !line.starts_with(b" ") && !line.starts_with(b"\t") {
            is_content = line
                .get(..NAME.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(NAME));
        }
        let block = if is_content { &mut content } else { &mut rest };
        block.extend_from_slice(line);
        if !line.ends_with(b"\n") {
            block.extend_from_slice(b"\r\n");
        }
    }
    (content, rest)
}

/// Base64 has four signs for three bytes. When its lines break such a group, no
/// line but the first one can be read alone.
fn is_in_odd_groups(head: &[u8]) -> bool {
    let line = head.split(|byte| *byte == b'\n').next().unwrap_or_default();
    let line = line.trim_ascii();
    line.len() >= BASE64_LINE
        && !line.len().is_multiple_of(4)
        && line
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || b"+/".contains(byte))
}

fn until_last_line_end(bytes: &[u8]) -> &[u8] {
    match bytes.iter().rposition(|byte| *byte == b'\n') {
        Some(end) => &bytes[..=end],
        // A single line without an end. Base64 stays readable in groups of
        // four.
        None => &bytes[..bytes.len() - bytes.len() % 4],
    }
}

fn after_first_line_end(bytes: &[u8]) -> &[u8] {
    match bytes.iter().position(|byte| *byte == b'\n') {
        Some(end) => &bytes[end + 1..],
        None => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_excerpt_is_a_message_of_its_own() {
        let header = b"Subject: Offer\r\nContent-Type: multipart/mixed;\r\n boundary=b\r\n\
                       From: a@example.com\r\n\r\n";
        let part = PartBytes {
            mime: b"Content-Type: text/plain\r\n\r\n".to_vec(),
            head: b"first line\r\nsecond, cu".to_vec(),
            tail: b"t in the middle\r\nlast line\r\n".to_vec(),
        };

        assert_eq!(
            String::from_utf8_lossy(&assemble(header, Some(&part))),
            "Subject: Offer\r\nFrom: a@example.com\r\nContent-Type: text/plain\r\n\r\n\
             first line\r\nlast line\r\n"
        );
    }

    #[test]
    fn the_end_of_data_in_odd_groups_is_left_out() {
        let line =
            |length: usize| [b"QUJD".repeat(length / 4), b"QUJD"[..length % 4].to_vec()].concat();
        for (length, is_kept) in [(76, true), (73, false)] {
            let part = PartBytes {
                mime: b"Content-Transfer-Encoding: base64\r\n".to_vec(),
                head: [&line(length), b"\r\n".as_slice()].concat(),
                tail: b"QU\r\nVEVTVA==\r\n".to_vec(),
            };
            let raw = assemble(b"Subject: Offer\r\n\r\n", Some(&part));
            assert_eq!(raw.ends_with(b"VEVTVA==\r\n"), is_kept, "{length}");
        }
    }
}
