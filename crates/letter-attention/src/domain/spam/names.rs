//! Whether an address belongs to a name.

use letter_core::Address;

use crate::domain::demand::{is_apostrophe, plain};

/// Shorter words stand in an address by chance.
const LEAST: usize = 4;
/// The beginning of a long word is enough: "novak@" of Jana Nováková.
const BEGINNING: usize = 5;

/// Whether the address of somebody has anything to do with his name. One that
/// bears no name, or one in letters that addresses do not have, tells nothing.
pub(super) fn is_named(sender: &Address) -> bool {
    let name = plain(&sender.name);
    !name.contains(|sign: char| sign.is_ascii_lowercase()) || bears(&sender.email, &sender.name)
}

/// Whether the address holds a word of the name, its initials or a word of few
/// letters that stands alone there.
pub(super) fn bears(email: &str, name: &str) -> bool {
    // "Club d'aviron" bears the word "aviron".
    let (email, name) = (plain(email), plain(&name.replace(is_apostrophe, " ")));
    let is_letter = |sign: char| sign.is_alphanumeric();
    let mut words: Vec<_> = name.split(|sign| !is_letter(sign)).collect();
    words.retain(|word| !word.is_empty());
    let mut parts = email.split(|sign| !is_letter(sign));
    let local = email.split('@').next().unwrap_or_default();

    let holds = |word: &&str| {
        let beginning: String = word.chars().take(BEGINNING).collect();
        beginning.chars().count() >= LEAST && email.contains(&beginning)
    };
    let initials: String = words
        .iter()
        .filter_map(|word| word.chars().next())
        .collect();
    words.iter().any(holds)
        || parts.any(|part| part.len() > 1 && words.contains(&part))
        || (words.len() > 2 && local.contains(&initials))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn people_offices_and_firms_bear_their_names() {
        for (name, email) in [
            ("Jan Vlček", "jvlcek@hill.example"),
            ("Jana Nováková", "novak@workshop.example"),
            ("Jan Bek", "bek@post.example"),
            ("Krajská hygienická stanice", "khsjmk@office.example"),
            ("Club d’aviron", "info@aviron-hill.example"),
            ("Shoe Store", "news@shoe-store.example"),
            ("Обувь", "wqxz@some-panel.example"),
            ("", "wqxz@some-panel.example"),
        ] {
            let sender = Address::new(name, email);
            assert!(is_named(&sender), "{name} <{email}>");
        }
        let shop = Address::new("Premium 3-Piece KnifeSet", "info@some-panel.example");
        assert!(!is_named(&shop));
    }
}
