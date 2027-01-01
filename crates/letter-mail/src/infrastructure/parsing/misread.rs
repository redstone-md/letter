//! Finds stored texts that an earlier version read with a wrong character set.

use encoding_rs::{BIG5, EUC_KR, Encoding, GBK, SHIFT_JIS, WINDOWS_1250, WINDOWS_1252};
use mail_parser::Charset;

use super::{charset::decode, latin};

/// What some senders name for every text.
const ASIAN: [(&Encoding, Charset); 4] = [
    (GBK, Charset::Gbk),
    (BIG5, Charset::Big5),
    (EUC_KR, Charset::EucKr),
    (SHIFT_JIS, Charset::ShiftJis),
];
/// Signs that are enough to tell, from the first letter beyond ASCII on.
const SAMPLE: usize = 4096;

/// Whether this version would read the source of a text in another way.
pub(crate) fn is_misread(text: &str) -> bool {
    let Some(start) = text.find(|sign: char| !sign.is_ascii()) else {
        return false;
    };
    if text.contains(char::REPLACEMENT_CHARACTER) {
        return true;
    }
    // The word around the first such letter belongs to the evidence.
    let start = text[..start].rfind(char::is_whitespace).unwrap_or(start);
    let sample: String = text[start..].chars().take(SAMPLE).collect();
    reread(&sample).is_some()
}

/// A text with its right letters. `None` for one that was read rightly, and for
/// one whose letters can only be found in its source.
pub(crate) fn reread(text: &str) -> Option<String> {
    if text.is_ascii() || text.contains(char::REPLACEMENT_CHARACTER) {
        return None;
    }
    if text.chars().any(is_asian) {
        let mut named = ASIAN.iter();
        return named.find_map(|(encoding, charset)| under(text, encoding, *charset));
    }
    under(text, WINDOWS_1252, Charset::Windows1252).or_else(|| {
        // Taken for texts without a name.
        let bytes = bytes_of(text, WINDOWS_1250)?;
        let found = latin::better(&bytes, Charset::Windows1250)?;
        Some(found.decode(&bytes).into_owned())
    })
}

/// The text that this version makes of its bytes under a name, when it is not
/// the one that the name alone gives.
fn under(text: &str, encoding: &'static Encoding, named: Charset) -> Option<String> {
    let bytes = bytes_of(text, encoding)?;
    let found = decode(&bytes, Some(named));
    (found != named.decode(&bytes)).then(|| found.into_owned())
}

/// Signs of Chinese, Japanese and Korean words.
fn is_asian(sign: char) -> bool {
    matches!(sign, '\u{3040}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}')
}

/// The bytes that a text was read from. `None` when it has letters that the
/// character set lacks, so that it was read with another one.
fn bytes_of(text: &str, encoding: &'static Encoding) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut buffer = [0; 4];
    for sign in text.chars() {
        let (encoded, _, is_missing) = encoding.encode(sign.encode_utf8(&mut buffer));
        if !is_missing {
            bytes.extend_from_slice(&encoded);
        } else if sign.is_alphabetic() {
            return None;
        } else {
            // Signs like "•" may come from the entities of a page.
            bytes.push(b' ');
        }
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_text_with_letters_of_another_alphabet_is_read_again() {
        for (stored, right) in [
            ("Pøipomínka: úèet za øíjen", "Připomínka: účet za říjen"),
            (
                "Bugün kargoya verdik, aðýr yük",
                "Bugün kargoya verdik, ağır yük",
            ),
        ] {
            assert_eq!(reread(stored).as_deref(), Some(right));
        }
        for right in [
            "Připomínka: účet za říjen",
            "La fattura è pronta, perché è così",
            "Søren Müller, José García",
            "Děkuji, Björn",
            "Tromsø und Gaëlle",
            "Kør din Škoda ind til service, tøv ikke",
            "Ваш счёт ещё открыт, 48 000 ₽",
            "您的订单已发货，请注意查收 £62.00",
        ] {
            assert!(!is_misread(right), "{right}");
        }
        assert!(is_misread("Ji\u{fffd}í Dvo\u{fffd}ák"));
    }
}
