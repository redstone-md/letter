//! Tells the character sets of Latin alphabets apart. Many programs name
//! iso-8859-1 for every text, which makes "è" of a Czech "č".

use chardetng::{EncodingDetector, Iso2022JpDetection, Utf8Detection};
use mail_parser::Charset;

/// So many letters beyond ASCII are needed against the word of the sender.
const TELLING: usize = 2;
/// So many are needed to say that a text is not Asian.
const CERTAIN: usize = 5;
/// Of a hundred such letters in a language, some belong to foreign names.
const FITTING: usize = 95;

/// The small letters beyond ASCII of each language. Faroese is left out, because
/// "Dvoøák" fits it. The detector knows its letters.
const ALPHABETS: &[&str] = &[
    "áčďéěíňóřšťúůýž",
    "áäčďéíĺľňóôŕšťúýž",
    "ąćęłńóśźż",
    "áéíóöőúüű",
    "ăâîşţșț",
    "čćšžđ",
    "äöüßéëè",
    "àâæçéèêëîïôœùûüÿ",
    "áéíñóúüïç",
    "àçèéíïòóúü",
    "àèéìíîòóùú",
    "áâãàçéêíóôõúü",
    "áéëíïóöúüèê",
    "æøåéèêóòôü",
    "åäöéüàšž",
    "áðéíóúýþæö",
    "çë",
    "áéíóú",
    "çğıöşüâîû",
    "ąčęėįšųūž",
    "āčēģīķļņšūž",
    "äöõüšž",
    "ċġħżàèìòù",
    "âêîôûŵŷáéíóúàèìòùäëïöüẅÿ",
];

/// The character set that makes a language of the bytes, when the named one
/// does not.
pub(super) fn better(bytes: &[u8], declared: Charset) -> Option<Charset> {
    let letters = letters_of(&declared.decode(bytes));
    if letters.len() < TELLING || is_language(&letters) {
        return None;
    }
    // Hungarian differs in two letters only, which the detector overlooks.
    let hungarian = letters.iter().any(|letter| "õû".contains(*letter));
    let guesses = [
        Some(detect(bytes)),
        hungarian.then_some(Charset::Windows1250),
    ];
    guesses
        .into_iter()
        .flatten()
        .find(|other| is_language(&letters_of(&other.decode(bytes))))
}

/// The most likely character set of a text without a name for it.
pub(super) fn guess(bytes: &[u8]) -> Charset {
    let found = detect(bytes);
    better(bytes, found).unwrap_or(found)
}

/// The character set of a European text that is named as Chinese, Japanese or
/// Korean. Such a text makes signs of three alphabets there.
pub(super) fn hidden(bytes: &[u8]) -> Option<Charset> {
    let found = guess(bytes);
    let letters = letters_of(&found.decode(bytes));
    (letters.len() >= CERTAIN && is_language(&letters)).then_some(found)
}

fn detect(bytes: &[u8]) -> Charset {
    let mut detector = EncodingDetector::new(Iso2022JpDetection::Deny);
    detector.feed(bytes, true);
    let found = detector.guess(None, Utf8Detection::Deny);
    Charset::from_label(found.name().as_bytes()).unwrap_or(Charset::Windows1250)
}

fn is_language(letters: &[char]) -> bool {
    ALPHABETS.iter().any(|alphabet| {
        let known = letters.iter().filter(|letter| alphabet.contains(**letter));
        known.count() * 100 >= letters.len() * FITTING
    })
}

/// The letters beyond ASCII, and signs that stand inside of words, where only a
/// wrong character set puts them.
fn letters_of(text: &str) -> Vec<char> {
    const ALLOWED: &str = "'’´·\u{ad}\u{a0}";
    let mut found = Vec::new();
    let mut before = ' ';
    let mut signs = text.chars().peekable();
    while let Some(sign) = signs.next() {
        let is_inside =
            before.is_alphabetic() && signs.peek().is_some_and(|next| next.is_alphabetic());
        let is_letter = sign.is_alphabetic() && !"ªº".contains(sign);
        if !sign.is_ascii() && (is_letter || is_inside && !ALLOWED.contains(sign)) {
            found.extend(sign.to_lowercase().next());
        }
        before = sign;
    }
    found
}
