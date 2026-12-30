//! The people in a vCard file of any version, as other programs export it.

use std::borrow::Cow;

use calcard::{
    Entry, Parser,
    vcard::{VCard, VCardProperty, VCardValue},
};
use encoding_rs::Encoding;
use letter_mail::is_usable_address;

use super::{book::tidy, tree::key};

/// Stands where a sign could not be read.
const UNREADABLE: char = '\u{fffd}';
const MOST_CARDS: usize = 50_000;
const MOST_ADDRESSES: usize = 50;

/// Somebody with an address, as the user's other address book has them.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Card {
    /// Empty when the file has none that can be read.
    pub name: String,
    /// In the stored form, each once.
    pub emails: Vec<String>,
}

#[derive(Debug, Default)]
pub(super) struct Cards {
    pub with_address: Vec<Card>,
    /// Phone numbers, groups and cards whose addresses are all broken.
    pub without_address: usize,
    /// The file goes on, but nobody knows so many people.
    pub is_cut: bool,
}

impl Cards {
    pub fn read(file: &[u8]) -> Self {
        let text = text(file);
        let mut parser = Parser::new(&text);
        let mut cards = Self::default();
        loop {
            let found = match parser.entry() {
                Entry::Eof => return cards,
                Entry::VCard(card) => card,
                _ => continue,
            };
            if cards.with_address.len() + cards.without_address == MOST_CARDS {
                cards.is_cut = true;
                return cards;
            }
            match Card::of(&found) {
                Some(card) => cards.with_address.push(card),
                None => cards.without_address += 1,
            }
        }
    }
}

impl Card {
    fn of(card: &VCard) -> Option<Self> {
        let mut emails: Vec<String> = Vec::new();
        for entry in card.properties(&VCardProperty::Email) {
            let written = entry.values.iter().filter_map(VCardValue::as_text);
            for email in written.map(|email| key(without_scheme(email))) {
                if is_usable_address(&email)
                    && !emails.contains(&email)
                    && emails.len() < MOST_ADDRESSES
                {
                    emails.push(email);
                }
            }
        }
        (!emails.is_empty()).then(|| Self {
            name: name(card),
            emails,
        })
    }
}

fn without_scheme(email: &str) -> &str {
    let email = email.trim();
    match email.split_at_checked("mailto:".len()) {
        Some((scheme, email)) if scheme.eq_ignore_ascii_case("mailto:") => email,
        _ => email,
    }
}

/// The name for display, else the one in parts, else the company.
fn name(card: &VCard) -> String {
    let texts = |property| -> Vec<&str> {
        let values = card.property(&property).map(|entry| entry.values.iter());
        values
            .into_iter()
            .flatten()
            .filter_map(first_text)
            .collect()
    };
    let shown = texts(VCardProperty::Fn).join(" ");
    let in_parts = match texts(VCardProperty::N).as_slice() {
        [family, given, middle, ..] => format!("{given} {middle} {family}"),
        [family, given] => format!("{given} {family}"),
        [only] => (*only).to_owned(),
        [] => String::new(),
    };
    let company = texts(VCardProperty::Org)
        .first()
        .copied()
        .unwrap_or_default()
        .to_owned();
    [shown, in_parts, company]
        .into_iter()
        .filter(|name| !name.contains(UNREADABLE))
        .map(|name| tidy(&name))
        .find(|name| !name.is_empty())
        .unwrap_or_default()
}

fn first_text(value: &VCardValue) -> Option<&str> {
    match value {
        VCardValue::Component(parts) => parts.first().map(String::as_str),
        value => value.as_text(),
    }
}

/// Old programs write each line in the charset it names, or in none.
fn text(file: &[u8]) -> Cow<'_, str> {
    if let Some((encoding, _)) = Encoding::for_bom(file) {
        return encoding.decode(file).0;
    }
    if let Ok(text) = std::str::from_utf8(file) {
        return Cow::Borrowed(text);
    }
    let lines = file.split_inclusive(|byte| *byte == b'\n').map(line);
    Cow::Owned(lines.collect())
}

fn line(line: &[u8]) -> Cow<'_, str> {
    let named = || {
        let head = line.split(|byte| *byte == b':').next()?;
        let head = String::from_utf8_lossy(head).to_ascii_lowercase();
        let (_, charset) = head.split_once("charset=")?;
        let charset = charset.split(';').next()?.trim_matches('"');
        Encoding::for_label(charset.as_bytes())
    };
    match (std::str::from_utf8(line), named()) {
        (Ok(line), _) => Cow::Borrowed(line),
        (Err(_), Some(charset)) => charset.decode_without_bom_handling(line).0,
        (Err(_), None) => String::from_utf8_lossy(line),
    }
}
