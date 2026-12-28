use std::borrow::Cow;

use mail_parser::{Charset, MessagePart};

/// Where a page names its own character set.
const HEAD: usize = 4096;
/// Bytes that are enough to tell the character sets apart.
const SAMPLE: usize = 8192;
/// A text with more damage than one sign in this many was not understood.
const DAMAGE: usize = 20;
/// The most frequent letters of Russian and Ukrainian.
const COMMON_CYRILLIC: &str = "оеаинтсрвлі";
/// Words of this length in a row are encoded data, not language.
const MAX_WORD: usize = 60;

pub(super) struct Decoded {
    pub text: String,
    /// The text is not what the sender wrote.
    pub is_damaged: bool,
}

/// The text of a part, also when its character set is missing or wrong.
pub(super) fn text_of(part: &MessagePart<'_>) -> Decoded {
    let bytes = part.decoded();
    let declared = declared_in(part).or_else(|| {
        let is_page = part.is_content_type("text", "html");
        is_page.then(|| named_in_page(&bytes)).flatten()
    });
    let text = decode(&bytes, declared).into_owned();
    let is_damaged =
        has_damage(&text) || (!part.has_known_transfer_encoding() && is_still_encoded(&text));
    Decoded { text, is_damaged }
}

pub(super) fn declared_in(part: &MessagePart<'_>) -> Option<Charset> {
    let kind = part.content_type()?;
    Charset::from_label(kind.attribute("charset")?.trim().as_bytes())
}

/// Decodes with the declared character set, unless the bytes contradict it.
pub(super) fn decode(bytes: &[u8], declared: Option<Charset>) -> Cow<'_, str> {
    if !bytes.is_ascii()
        && !declared.is_some_and(may_look_like_utf8)
        && let Ok(text) = std::str::from_utf8(bytes)
    {
        // By accident, no text of a one-byte character set is valid UTF-8.
        return Cow::Borrowed(text);
    }
    match declared {
        Some(Charset::Utf8) | None if bytes.is_ascii() => String::from_utf8_lossy(bytes),
        Some(Charset::Utf8) | None => guess(bytes).decode(bytes),
        Some(charset) => charset.decode(bytes),
    }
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
    let sample: Vec<u8> = bytes
        .iter()
        .copied()
        .filter(|byte| *byte != b'\n')
        .collect();
    let first = sample.iter().position(|byte| !byte.is_ascii()).unwrap_or(0);
    let sample = &sample[first..sample.len().min(first + SAMPLE)];
    let high = sample.iter().filter(|byte| !byte.is_ascii()).count();
    let pairs = sample
        .windows(2)
        .filter(|pair| pair.iter().all(|byte| !byte.is_ascii()))
        .count();
    // Accented letters stand alone, Cyrillic ones side by side.
    if pairs * 2 < high {
        return Charset::Windows1250;
    }
    let score = |charset: Charset| {
        let text = charset.decode(sample).to_lowercase();
        text.chars()
            .filter(|sign| COMMON_CYRILLIC.contains(*sign))
            .count()
    };
    if score(Charset::Koi8U) > score(Charset::Windows1251) {
        Charset::Koi8U
    } else {
        Charset::Windows1251
    }
}

fn named_in_page(bytes: &[u8]) -> Option<Charset> {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(HEAD)]).to_ascii_lowercase();
    let (_, rest) = head.split_once("charset=")?;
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
