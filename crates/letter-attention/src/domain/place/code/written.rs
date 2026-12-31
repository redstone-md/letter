//! How a code is written in a mail, and what the page wants that asks for it.

use std::{fmt, ops::Range};

use chrono::TimeDelta;

/// A code that a text brings.
#[derive(Clone, PartialEq, Eq)]
pub struct OneTimeCode {
    pub(super) written: String,
    pub(super) life: TimeDelta,
}

/// A code must not get into a log by accident.
impl fmt::Debug for OneTimeCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OneTimeCode")
            .field("life", &self.life)
            .finish_non_exhaustive()
    }
}

/// What senders put before the hyphen to say what the number is. No page wants it
/// typed.
const LABELS: [&str; 7] = ["FB", "PIN", "TAN", "OTP", "ID", "No", "Code"];

impl OneTimeCode {
    /// What belongs on the clipboard. Fields for digits often take only so many
    /// signs, so spaces, hyphens and the letter of "G-482913", which the page
    /// itself shows, are left out, and so are the labels. A code with letters is
    /// given as it stands, and any others in front are part of it: "KX-90417".
    pub fn copied(&self) -> String {
        let has_letters = |part: &str| part.contains(|sign: char| sign.is_ascii_alphabetic());
        let is_label = |mark: &str| LABELS.iter().any(|label| mark.eq_ignore_ascii_case(label));
        let digits = match self.written.split_once('-') {
            Some((mark, number))
                if is_label(mark)
                    || (number.len() >= 5 && mark.len() == 1 && has_letters(mark)) =>
            {
                number
            }
            _ => &self.written,
        };
        if has_letters(digits) {
            return self.written.clone();
        }
        digits.chars().filter(char::is_ascii_digit).collect()
    }

    /// The same for the eye: "482 913".
    pub fn shown(&self) -> String {
        let copied = self.copied();
        let is_number = copied.bytes().all(|sign| sign.is_ascii_digit());
        match copied.len() {
            6 | 8 if is_number => {
                let (one, other) = copied.split_at(copied.len() / 2);
                format!("{one} {other}")
            }
            _ => copied,
        }
    }

    /// How long after its arrival it is worth something.
    pub fn life(&self) -> TimeDelta {
        self.life
    }
}

/// Whether nothing around makes it a part of something longer: a telephone
/// number, a date, an amount, an address.
pub(super) fn stands_alone(text: &str, at: &Range<usize>) -> bool {
    let is_part = |sign: char| "+-/#_=&@%".contains(sign);
    let mut before = text[..at.start].chars().rev();
    let is_continued = match before.next() {
        // "+420 482 913"; "10 482 913" as well.
        Some(' ' | '\u{a0}' | '\u{202f}') => {
            before.next().is_some_and(|sign| sign.is_ascii_digit())
        }
        Some(sign) => is_part(sign) || (".,".contains(sign)),
        None => false,
    };
    let mut after = text[at.end..].chars();
    let goes_on = match after.next() {
        Some(' ' | '\u{a0}' | '\u{202f}') => after.next().is_some_and(|sign| sign.is_ascii_digit()),
        Some('-' | '.' | ':') => after.next().is_some_and(char::is_alphanumeric),
        Some(sign) => "/_=&@%".contains(sign),
        None => false,
    };
    !is_continued && !goes_on
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_copied_as_its_page_takes_it() {
        for (written, copied, shown) in [
            ("482913", "482913", "482 913"),
            ("482 913", "482913", "482 913"),
            ("123-456", "123456", "123 456"),
            ("48 29 13", "482913", "482 913"),
            ("4829-1345", "48291345", "4829 1345"),
            ("G-482913", "482913", "482 913"),
            ("FB-48291", "48291", "48291"),
            ("Code-482913", "482913", "482 913"),
            ("PIN-4829", "4829", "4829"),
            ("KX-90417", "KX-90417", "KX-90417"),
            ("4829", "4829", "4829"),
            ("5F3KP", "5F3KP", "5F3KP"),
            ("ABCD-EFGH", "ABCD-EFGH", "ABCD-EFGH"),
            ("AB12-9XK4", "AB12-9XK4", "AB12-9XK4"),
        ] {
            let code = OneTimeCode {
                written: written.to_owned(),
                life: TimeDelta::minutes(15),
            };
            assert_eq!((code.copied(), code.shown()), (copied.into(), shown.into()));
            assert!(!format!("{code:?}").contains(written));
        }
    }
}
