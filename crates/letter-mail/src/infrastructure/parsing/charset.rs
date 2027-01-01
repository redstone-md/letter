use std::borrow::Cow;

use mail_parser::{Charset, DecodeProblems, Encoding, MessagePart};

use super::{
    alphabet::{self, Verdict},
    latin,
};

/// Where a page names its own character set. Some have long styles before it.
const HEAD: usize = 64 * 1024;
/// A text with more damage than one sign in this many was not understood.
const DAMAGE: usize = 20;
/// Letters beyond ASCII after which valid UTF-8 is UTF-8, whatever its name.
const CERTAIN: usize = 8;
/// Words of this length in a row are encoded data, not language.
const MAX_WORD: usize = 60;

pub(super) struct Decoded {
    pub text: String,
    /// The text is not what the sender wrote.
    pub is_damaged: bool,
}

/// The text of a part, also when its character set is missing or wrong.
pub(super) fn text_of(part: &MessagePart<'_>) -> Decoded {
    let (bytes, is_garbled) = bytes_of(part);
    let declared = declared_in(part).or_else(|| {
        let is_page = part.is_content_type("text", "html");
        is_page.then(|| named_in_page(&bytes)).flatten()
    });
    let (text, is_doubtful) = understand(&bytes, declared);
    let text = text.into_owned();
    let is_damaged = is_garbled
        || is_doubtful
        || has_damage(&text)
        || (!part.has_known_transfer_encoding() && is_still_encoded(&text));
    Decoded { text, is_damaged }
}

/// The bytes of a text part, and whether some of them could not be decoded.
fn bytes_of<'m>(part: &MessagePart<'m>) -> (Cow<'m, [u8]>, bool) {
    let (bytes, problems) = part.decoded_checked();
    let is_garbled = problems.contains(DecodeProblems::MALFORMED_TRANSFER_ENCODING);
    if part.encoding() != Encoding::Base64 {
        return (bytes, false);
    }
    // Spaces are allowed in it, so words may pass for data.
    if !is_garbled && is_words(&bytes) {
        return (bytes, false);
    }
    // Lists add their footer to it as plain text, and some senders name an
    // encoding that they did not use. Decoded, those words are noise.
    let raw = part.raw_body();
    let mut start = 0;
    let plain = raw.split_inclusive(|byte| *byte == b'\n').find_map(|line| {
        let here = start;
        start += line.len();
        is_plain(line.trim_ascii()).then_some(here)
    });
    let Some(plain) = plain else {
        return (bytes, is_garbled);
    };
    let (encoded, plain) = raw.split_at(plain);
    let (decoded, is_garbled) = Encoding::Base64.decode_checked(encoded);
    let signs = encoded.iter().filter(|byte| !byte.is_ascii_whitespace());
    if is_garbled || signs.count() % 4 != 0 {
        return (Cow::Borrowed(raw), true);
    }
    ([&decoded, plain].join(&b'\n').into(), false)
}

fn is_words(bytes: &[u8]) -> bool {
    std::str::from_utf8(bytes).is_ok_and(|text| {
        !text
            .chars()
            .any(|sign| sign.is_control() && !sign.is_whitespace())
    })
}

/// Whether a line inside an encoded body was never encoded.
fn is_plain(line: &[u8]) -> bool {
    line.iter().any(|byte| *byte == b' ' || !byte.is_ascii())
        || (!line.is_empty() && line.iter().all(|byte| b"-_*".contains(byte)))
}

pub(super) fn declared_in(part: &MessagePart<'_>) -> Option<Charset> {
    let kind = part.content_type()?;
    Charset::from_label(kind.attribute("charset")?.trim().as_bytes())
}

/// Decodes with the declared character set, unless the bytes contradict it.
pub(super) fn decode(bytes: &[u8], declared: Option<Charset>) -> Cow<'_, str> {
    understand(bytes, declared).0
}

/// `decode`, and whether it may have used the wrong character set.
fn understand(bytes: &[u8], declared: Option<Charset>) -> (Cow<'_, str>, bool) {
    if !bytes.is_ascii()
        && (!declared.is_some_and(may_look_like_utf8) || is_surely_utf8(bytes))
        && let Ok(text) = std::str::from_utf8(bytes)
    {
        // By accident, no text of a one-byte character set is valid UTF-8.
        return (Cow::Borrowed(text), false);
    }
    // UTF-7 has no such bytes.
    let declared = declared.filter(|charset| *charset != Charset::Utf7 || bytes.is_ascii());
    match declared {
        Some(Charset::Utf8) | None if bytes.is_ascii() => (String::from_utf8_lossy(bytes), false),
        Some(Charset::Utf8) | None => (guess(bytes).decode(bytes), false),
        Some(charset) if may_look_like_utf8(charset) => {
            let charset = latin::hidden(alphabet::beginning(bytes)).unwrap_or(charset);
            (charset.decode(bytes), false)
        }
        Some(charset) => match alphabet::check(bytes, charset) {
            Verdict::Fits => (charset.decode(bytes), false),
            Verdict::IsRather(other) => (other.decode(bytes), false),
            Verdict::Doubtful => (charset.decode(bytes), true),
        },
    }
}

/// Chinese, Japanese and Korean text of this length is no valid UTF-8 by accident.
fn is_surely_utf8(bytes: &[u8]) -> bool {
    std::str::from_utf8(bytes)
        .is_ok_and(|text| text.chars().filter(|sign| !sign.is_ascii()).count() >= CERTAIN)
}

/// Character sets of two bytes per sign, which can form valid UTF-8.
fn may_look_like_utf8(charset: Charset) -> bool {
    matches!(
        charset,
        Charset::ShiftJis
            | Charset::Big5
            | Charset::EucJp
            | Charset::EucKr
            | Charset::Gb18030
            | Charset::Gbk
            | Charset::Utf16
            | Charset::Utf16Le
            | Charset::Utf16Be
    )
}

/// For bytes that are not valid UTF-8.
fn guess(bytes: &[u8]) -> Charset {
    if bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]) {
        return Charset::Utf16;
    }
    let (mut signs, mut errors) = (0, 0);
    for chunk in bytes.utf8_chunks() {
        signs += chunk
            .valid()
            .chars()
            .filter(|sign| !sign.is_ascii())
            .count();
        errors += usize::from(!chunk.invalid().is_empty());
    }
    if signs > errors {
        return Charset::Utf8;
    }
    alphabet::guess(bytes)
}

fn named_in_page(bytes: &[u8]) -> Option<Charset> {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(HEAD)]).to_ascii_lowercase();
    let head = head.split("<body").next()?;
    // Scripts and styles before it may name another one.
    let (_, rest) = head
        .split("<meta")
        .skip(1)
        .find_map(|tag| tag.split('>').next()?.split_once("charset="))?;
    let label: String = rest
        .trim_start_matches(['"', '\'', ' '])
        .chars()
        .take_while(|sign| sign.is_ascii_alphanumeric() || "-_:".contains(*sign))
        .collect();
    let charset = Charset::from_label(label.as_bytes())?;
    // The name was readable, so the page has one byte for each Latin letter.
    let is_wide = matches!(
        charset,
        Charset::Utf16 | Charset::Utf16Le | Charset::Utf16Be
    );
    (!is_wide).then_some(charset)
}

fn has_damage(text: &str) -> bool {
    let lost = text.matches(char::REPLACEMENT_CHARACTER).count();
    lost > 0 && lost * DAMAGE > text.chars().count()
}

/// Whether a body with an unknown transfer encoding is still encoded. Many
/// senders misspell "8bit", and their text is fine.
fn is_still_encoded(text: &str) -> bool {
    let first = text.lines().find(|line| !line.trim().is_empty());
    first.is_some_and(|line| {
        line.starts_with("begin ") || (line.len() >= MAX_WORD && !line.trim().contains(' '))
    })
}
