//! The letter that a `mailto:` link asks for (RFC 6068).

use std::borrow::Cow;

use letter_core::Address;
use percent_encoding::percent_decode_str;

use super::draft::Draft;

const SCHEME: &str = "mailto:";
/// Browsers and systems cut links far below this.
const MAX_LENGTH: usize = 32 * 1024;
/// More than anybody checks before sending.
const MAX_PEOPLE: usize = 100;

impl Draft {
    /// `None` when it is no such link. Only people, subject and text are taken:
    /// a page may not attach files or set other headers.
    pub fn from_link(link: &str) -> Option<Self> {
        let scheme = link.get(..SCHEME.len())?;
        if link.len() > MAX_LENGTH || !scheme.eq_ignore_ascii_case(SCHEME) {
            return None;
        }
        let link = link[SCHEME.len()..].split('#').next()?;
        let (people, fields) = link.split_once('?').unwrap_or((link, ""));
        let mut draft = Self::default();
        add_people(&mut draft.to, people);
        for field in fields.split('&') {
            let (name, value) = field.split_once('=').unwrap_or((field, ""));
            match name.to_ascii_lowercase().as_str() {
                "to" => add_people(&mut draft.to, value),
                "cc" => add_people(&mut draft.cc, value),
                "bcc" => add_people(&mut draft.bcc, value),
                "subject" => draft.subject = one_line(&decoded(value)),
                "body" => draft.body = text(&decoded(value)),
                _ => {}
            }
        }
        Some(draft)
    }
}

/// A comma inside an address is written as `%2C`, so the list is divided first.
fn add_people(people: &mut Vec<Address>, list: &str) {
    for part in list.split(',') {
        let person = Address::parse_list(&one_line(&decoded(part)));
        let room = MAX_PEOPLE.saturating_sub(people.len());
        people.extend(person.into_iter().filter(Address::is_complete).take(room));
    }
}

/// A plus is a plus here, other than in a form.
fn decoded(value: &str) -> Cow<'_, str> {
    percent_decode_str(value).decode_utf8_lossy()
}

/// A line break in a head would begin another header.
fn one_line(value: &str) -> String {
    let words = value.split(|sign: char| sign.is_whitespace() || sign.is_control());
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    words.join(" ")
}

fn text(value: &str) -> String {
    let value = value.replace("\r\n", "\n").replace('\r', "\n");
    let is_text = |sign: &char| !sign.is_control() || matches!(sign, '\n' | '\t');
    value.chars().filter(is_text).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_fills_in_people_subject_and_text() {
        let link = "MailTo:eva%2Blist@example.com,Jan%20%3Cjan@example.com%3E?cc=ann@example.com\
                    &Subject=1%2B1+%D0%B4%D0%B0&body=Hello%0D%0AEva&bcc=not-an-address\
                    &attach=C:%5Csecret.txt#top";
        let draft = Draft::from_link(link).expect("a letter");

        let to: Vec<_> = draft.to.iter().map(Address::typed).collect();
        assert_eq!(to, ["eva+list@example.com", "Jan <jan@example.com>"]);
        assert_eq!(draft.cc[0].email, "ann@example.com");
        assert!(draft.bcc.is_empty() && draft.files.is_empty());
        assert_eq!(draft.subject, "1+1+да");
        assert_eq!(draft.body, "Hello\nEva");
    }

    #[test]
    fn a_hostile_link_adds_no_header_and_does_no_harm() {
        let link = "mailto:a@example.com?subject=Hi%0D%0ABcc:%20x@example.org&body=%00%FF%";
        let draft = Draft::from_link(link).expect("a letter");
        assert_eq!(draft.subject, "Hi Bcc: x@example.org");
        assert_eq!(draft.body, "\u{fffd}%");

        assert_eq!(Draft::from_link("mailto:"), Some(Draft::default()));
        for other in ["", "ma", "письмо-", "https://example.com"] {
            assert_eq!(Draft::from_link(other), None);
        }
        let crowd = format!("mailto:{}", "a@example.com,".repeat(1000));
        assert_eq!(Draft::from_link(&crowd).map(|it| it.to.len()), Some(100));
    }
}
