//! Tells the one-byte character sets apart by the words that they make.

use mail_parser::Charset;

use super::latin;

/// Bytes that are enough for it.
const SAMPLE: usize = 8192;
/// Enough for the beginning of the word in which the sample starts.
const BEFORE: usize = 64;
/// The most frequent letters of Russian and Ukrainian. They make up two thirds
/// of a text, and a quarter of what the wrong character set makes of it.
const COMMON_CYRILLIC: &str = "оеаинтсрвлі";
/// A text with a larger share of them, in percent, is Russian or Ukrainian.
const CONVINCING: usize = 50;
/// Taken off a share when most letters are capitals. The wrong one of two
/// Cyrillic character sets swaps them with the small ones.
const CAPITALS: usize = 12;
/// So many letters beyond ASCII say something about a language.
const TELLING: usize = 5;

const CYRILLIC: [Charset; 3] = [Charset::Windows1251, Charset::Koi8U, Charset::Iso8859_5];

/// What the bytes say about the character set that the sender named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Verdict {
    Fits,
    IsRather(Charset),
    /// Neither the named one nor another makes words of them.
    Doubtful,
}

pub(super) fn check(bytes: &[u8], declared: Charset) -> Verdict {
    let sample = Sample::of(bytes);
    if is_latin(declared)
        && !(sample.letters() >= TELLING && sample.is_beyond_latin())
        && let Some(other) = latin::better(sample.words(bytes), declared)
    {
        return Verdict::IsRather(other);
    }
    if sample.letters() < TELLING {
        return Verdict::Fits;
    }
    let is_cyrillic = CYRILLIC.contains(&declared) || declared == Charset::Koi8R;
    if !is_cyrillic && !(is_latin(declared) && sample.is_beyond_latin()) {
        return Verdict::Fits;
    }
    if is_cyrillic && sample.share(declared) >= CONVINCING {
        return Verdict::Fits;
    }
    let best = sample.best();
    if sample.share(best) >= CONVINCING {
        Verdict::IsRather(best)
    } else if is_cyrillic {
        // Names and codes have no usual letters, and Bulgarian or Serbian has
        // others. The sender knows better.
        Verdict::Fits
    } else if latin::guess(bytes) == Charset::Windows1253 {
        Verdict::IsRather(Charset::Windows1253)
    } else {
        Verdict::Doubtful
    }
}

/// For bytes without a name, or with one that is certainly wrong.
pub(super) fn guess(bytes: &[u8]) -> Charset {
    let sample = Sample::of(bytes);
    let best = sample.best();
    if sample.is_beyond_latin() && sample.share(best) >= CONVINCING {
        best
    } else {
        latin::guess(sample.words(bytes))
    }
}

/// Alphabets that add some letters to those of ASCII.
fn is_latin(charset: Charset) -> bool {
    matches!(
        charset,
        Charset::Windows1250
            | Charset::Windows1252
            | Charset::Windows1254
            | Charset::Windows1257
            | Charset::Windows1258
            | Charset::Iso8859_2
            | Charset::Iso8859_3
            | Charset::Iso8859_4
            | Charset::Iso8859_9
            | Charset::Iso8859_10
            | Charset::Iso8859_13
            | Charset::Iso8859_14
            | Charset::Iso8859_15
            | Charset::Iso8859_16
    )
}

/// The beginning of a text, from its first letter beyond ASCII.
struct Sample<'a>(&'a [u8]);

impl<'a> Sample<'a> {
    fn of(bytes: &'a [u8]) -> Self {
        let start = bytes.iter().position(|byte| !byte.is_ascii());
        let sample = &bytes[start.unwrap_or(0)..];
        Self(&sample[..sample.len().min(SAMPLE)])
    }

    /// The sample with the ASCII letters that stand right before it.
    fn words(&self, bytes: &'a [u8]) -> &'a [u8] {
        let start = bytes.iter().position(|byte| !byte.is_ascii());
        let start = start.unwrap_or(0).saturating_sub(BEFORE);
        &bytes[start..bytes.len().min(start + SAMPLE)]
    }

    fn letters(&self) -> usize {
        self.0.iter().filter(|byte| is_letter(**byte)).count()
    }

    /// Whether whole words consist of letters beyond ASCII. In languages with
    /// a Latin alphabet such letters stand among others.
    fn is_beyond_latin(&self) -> bool {
        let (mut whole, mut mixed) = (0, 0);
        let is_part = |byte: &u8| byte.is_ascii_alphabetic() || is_letter(*byte);
        for word in self.0.split(|byte| !is_part(byte)) {
            let foreign = word.iter().filter(|byte| is_letter(**byte)).count();
            if foreign > 1 && foreign == word.len() {
                whole += 1;
            } else if foreign > 0 && foreign < word.len() {
                mixed += 1;
            }
        }
        whole > mixed
    }

    fn best(&self) -> Charset {
        let shares = CYRILLIC.map(|charset| (self.share(charset), charset));
        // The first of equals: windows-1251 is the most common.
        let best = shares.into_iter().rev().max_by_key(|(share, _)| *share);
        best.map_or(Charset::Windows1251, |(_, charset)| charset)
    }

    /// How much a text looks like Russian or Ukrainian: usual letters among all
    /// beyond ASCII, in percent.
    fn share(&self, charset: Charset) -> usize {
        let text = charset.decode(self.0);
        let (mut all, mut common, mut capitals) = (0, 0, 0);
        for sign in text.chars().filter(|sign| !sign.is_ascii()) {
            all += 1;
            capitals += usize::from(sign.is_uppercase());
            let is_common = |small| COMMON_CYRILLIC.contains(small);
            common += usize::from(sign.to_lowercase().any(is_common));
        }
        let share = common * 100 / all.max(1);
        if capitals * 2 > all {
            share.saturating_sub(CAPITALS)
        } else {
            share
        }
    }
}

/// In all these character sets the letters stand above the signs. A few letters
/// stand lower, which only splits their word.
fn is_letter(byte: u8) -> bool {
    byte >= 0xc0
}
