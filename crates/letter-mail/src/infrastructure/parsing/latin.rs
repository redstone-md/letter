//! Tells the character sets of Latin alphabets apart. Many programs name
//! iso-8859-1 for every text, which makes "è" of a Czech "č".

use chardetng::{EncodingDetector, Iso2022JpDetection, Utf8Detection};
use mail_parser::Charset;

use super::sense::Sense;

/// So many letters beyond ASCII are needed against the word of the sender.
const TELLING: usize = 2;
/// So many are needed to say that a text is not Asian.
const CERTAIN: usize = 5;
/// The usual ones, the most common first.
const USUAL: [Charset; 4] = [
    Charset::Windows1252,
    Charset::Windows1250,
    Charset::Windows1254,
    Charset::Windows1257,
];

/// The character set that makes a language of the bytes, when the named one
/// certainly does not. A name that only looks strange stays: a text may quote
/// people of several countries.
pub(super) fn better(bytes: &[u8], declared: Charset) -> Option<Charset> {
    let named = Sense::of(&declared.decode(bytes));
    if named.letters < TELLING || !named.is_nonsense() {
        return None;
    }
    candidates(bytes).find(|other| {
        let sense = Sense::read(bytes, *other);
        // Another set that makes signs of letters lost something.
        sense.is_language() && sense.letters >= named.letters
    })
}

/// The most likely character set of a text without a name for it.
pub(super) fn guess(bytes: &[u8]) -> Charset {
    let found = detect(bytes);
    if !is_latin(found) {
        return found;
    }
    // The first of equals.
    let best = candidates(bytes).min_by_key(|it| Sense::read(bytes, *it).doubts());
    best.unwrap_or(found)
}

/// The character set of a European text that is named as Chinese, Japanese or
/// Korean. Such a text makes signs of three alphabets there.
pub(super) fn hidden(bytes: &[u8]) -> Option<Charset> {
    let found = guess(bytes);
    let sense = Sense::read(bytes, found);
    let (_, odd) = sense.doubts();
    (sense.letters >= CERTAIN && sense.is_language() && odd == 0).then_some(found)
}

/// Alphabets that add some letters to those of ASCII.
pub(super) fn is_latin(charset: Charset) -> bool {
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

/// The most likely first.
fn candidates(bytes: &[u8]) -> impl Iterator<Item = Charset> {
    let found = detect(bytes);
    // Both have the same letters. The detector makes Czech letters of the signs
    // « and », and takes "ľ" of one for "ž" of the other.
    let alike = (found == Charset::Iso8859_2).then_some(Charset::Windows1250);
    alike.into_iter().chain([found]).chain(USUAL)
}

fn detect(bytes: &[u8]) -> Charset {
    let mut detector = EncodingDetector::new(Iso2022JpDetection::Deny);
    detector.feed(bytes, true);
    let found = detector.guess(None, Utf8Detection::Deny);
    Charset::from_label(found.name().as_bytes()).unwrap_or(Charset::Windows1250)
}
