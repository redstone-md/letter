//! One spelling for capitals, accents and the many apostrophes.

use unicode_normalization::char::decompose_canonical;

/// Signs inside a word that nobody sees: soft hyphens, joiners and accents
/// written as characters of their own.
pub fn is_dropped(sign: char) -> bool {
    matches!(sign,
        '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}' | '\u{300}'..='\u{36f}')
}

pub fn is_apostrophe(sign: char) -> bool {
    matches!(sign, '\'' | '’' | 'ʼ' | '`')
}

/// The plain form of a word: small letters without accents.
///
/// Every language is often written without them, and й, ї, ё also arrive as two
/// characters, so both sides of a comparison lose them.
pub fn plain(word: &str) -> String {
    let mut plain = String::with_capacity(word.len());
    fold_into(word, &mut plain);
    plain
}

/// Adds the plain form of `word` to `plain`.
pub fn fold_into(word: &str, plain: &mut String) {
    for sign in word.chars() {
        if sign.is_ascii() {
            if !is_apostrophe(sign) {
                plain.push(sign.to_ascii_lowercase());
            }
        } else if !is_dropped(sign) && !is_apostrophe(sign) {
            for lower in sign.to_lowercase() {
                fold_letter(lower, plain);
            }
        }
    }
}

fn fold_letter(sign: char, plain: &mut String) {
    let letters = match sign {
        // Letters of their own, which no decomposition takes apart.
        'ß' => "ss",
        'æ' => "ae",
        'œ' => "oe",
        'þ' => "th",
        'ø' => "o",
        'ł' => "l",
        'đ' | 'ð' => "d",
        'ħ' => "h",
        'ı' => "i",
        'ŧ' => "t",
        'ς' => "σ",
        'ґ' => "г",
        // The point of the Catalan "l·l".
        '·' => "",
        _ => {
            decompose_canonical(sign, |part| {
                if !is_dropped(part) {
                    plain.push(part);
                }
            });
            return;
        }
    };
    plain.push_str(letters);
}
