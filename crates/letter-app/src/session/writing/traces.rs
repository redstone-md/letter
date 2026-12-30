//! Account numbers and hosts in a text, which tell a letter from the mail before
//! it.

use std::{collections::BTreeSet, sync::LazyLock};

use regex::Regex;

use super::checks::LOOKED_AT;

static ACCOUNTS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b[A-Z]{2}\d{2}(?: ?[A-Z0-9]{4}){2,7}(?: ?[A-Z0-9]{1,3})?\b")
        .expect("the pattern is a constant")
});

/// Account numbers (IBAN) whose check digits are right, without spaces.
pub fn accounts_in(text: &str) -> BTreeSet<String> {
    let text = &text[..text.floor_char_boundary(LOOKED_AT)];
    let found = ACCOUNTS.find_iter(text).map(|found| {
        let signs = found.as_str().chars();
        signs
            .filter(|sign| !sign.is_whitespace())
            .collect::<String>()
    });
    found.filter(|number| is_iban(number)).collect()
}

/// The check of ISO 7064, MOD 97-10.
fn is_iban(number: &str) -> bool {
    let (Some(head), Some(rest)) = (number.get(..4), number.get(4..)) else {
        return false;
    };
    let digits = rest
        .chars()
        .chain(head.chars())
        .map(|sign| sign.to_digit(36));
    let remainder = digits.into_iter().try_fold(0, |sum, digit| {
        let digit = digit?;
        Some((sum * if digit > 9 { 100 } else { 10 } + digit) % 97)
    });
    number.len() >= 15 && remainder == Some(1)
}

static HOSTS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\bhttps?://(?:www\.)?([\p{L}\d.-]+\.\p{L}{2,})")
        .expect("the pattern is a constant")
});

/// Hosts of the links in a text, lowercase.
pub fn domains_in(text: &str) -> BTreeSet<String> {
    let text = &text[..text.floor_char_boundary(LOOKED_AT)];
    let hosts = HOSTS.captures_iter(text);
    hosts
        .filter_map(|host| Some(host.get(1)?.as_str().to_lowercase()))
        .collect()
}
