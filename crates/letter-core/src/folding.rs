//! One spelling for what is searched and for what is typed.

use std::borrow::Cow;

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// The text in lowercase and without accents, the same in every language.
///
/// A search must find `Straße` by `strasse`, `Αθήνα` by `αθηνα`, and `IŞIK` by
/// `ışık`, which no single alphabet's rule for capitals does. Signs that nobody
/// sees, such as soft hyphens, must not divide a word, nor the apostrophe of
/// Ukrainian, which is typed in four ways or left out.
pub fn fold(text: &str) -> Cow<'_, str> {
    if text.is_ascii() {
        return if text.bytes().any(|byte| byte.is_ascii_uppercase()) {
            Cow::Owned(text.to_ascii_lowercase())
        } else {
            Cow::Borrowed(text)
        };
    }
    let mut folded = String::with_capacity(text.len());
    let mut before = ' ';
    for sign in text.nfd() {
        match sign {
            '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}' => continue,
            '\'' | '’' | '`' | '\u{2bc}' if is_cyrillic(before) => continue,
            // It counts as a letter, but only divides words elsewhere.
            '\u{2bc}' => folded.push('\''),
            _ if is_accent(sign) => continue,
            // One sign at a time, so a Greek sigma is never a final one.
            _ => sign
                .to_lowercase()
                .filter(|small| !is_accent(*small))
                .for_each(|small| push_plain(&mut folded, small)),
        }
        before = sign;
    }
    Cow::Owned(folded)
}

/// Marks of other scripts are vowels and stay.
fn is_accent(sign: char) -> bool {
    is_combining_mark(sign) && ('\u{300}'..='\u{36f}').contains(&sign)
}

fn is_cyrillic(sign: char) -> bool {
    ('\u{400}'..='\u{4ff}').contains(&sign)
}

/// Letters that have no form without their accent, or two spellings.
fn push_plain(folded: &mut String, sign: char) {
    let plain = match sign {
        'ґ' => "г",
        'ς' => "σ",
        'ß' => "ss",
        'æ' => "ae",
        'œ' => "oe",
        'þ' => "th",
        'ı' => "i",
        'ł' => "l",
        'ø' => "o",
        'đ' | 'ð' => "d",
        'ħ' => "h",
        'ŀ' => "l",
        _ => return folded.push(sign),
    };
    folded.push_str(plain);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_word_has_one_spelling() {
        for (written, typed) in [
            ("IŞIK", "ışık"),
            ("İSTANBUL", "istanbul"),
            ("Diyarbakır", "DIYARBAKIR"),
            ("Αθήνα", "ΑΘΗΝΑ"),
            ("Οδυσσεύς", "ΟΔΥΣΣΕΥΣ"),
            ("προϋπολογισμός", "προυπολογισμοσ"),
            ("Straße", "STRASSE"),
            ("Größe", "grosse"),
            ("Łódź", "lodz"),
            ("Smørrebrød", "smorrebrod"),
            ("Þingvellir", "thingvellir"),
            ("Ħamrun", "hamrun"),
            ("cœur", "COEUR"),
            ("п’ять", "п'ять"),
            ("Ёлка", "елка"),
            ("Ґанок", "ганок"),
        ] {
            assert_eq!(fold(written), fold(typed), "{written}");
        }
    }
}
