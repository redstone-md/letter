//! Names of servers and domains inside a sentence.

use std::net::IpAddr;

/// Whether a word is a host name such as "api.example.com" and no link.
pub(crate) fn names_address(sentence: &str) -> bool {
    words(sentence).any(is_host)
}

/// Every host name in a text, in small letters.
pub(crate) fn host_names(text: &str) -> impl Iterator<Item = String> {
    let hosts = words(text).filter(|word| is_host(word));
    hosts.map(|word| word.trim_end_matches('.').to_lowercase())
}

/// Whether a sentence names the domain itself or a server in it.
pub(crate) fn names_domain(sentence: &str, domain: &str) -> bool {
    words(sentence).any(|word| {
        let word = word.trim_end_matches('.').to_lowercase();
        let rest = word.strip_suffix(domain);
        rest.is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
    })
}

/// Whether a provider speaks of one certain thing: a host, an address, a
/// server such as "nw-14" or the number of a customer. A year is no number.
pub(crate) fn names_one_thing(sentence: &str) -> bool {
    words(sentence).any(|word| {
        let word = word.trim_end_matches('.');
        let is_year = word.len() == 4 && (word.starts_with("19") || word.starts_with("20"));
        let is_number = word.len() > 3 && word.bytes().all(|sign| sign.is_ascii_digit());
        let is_server = word.split_once('-').is_some_and(|(name, number)| {
            !name.is_empty()
                && !number.is_empty()
                && name.chars().all(char::is_alphabetic)
                && number.bytes().all(|sign| sign.is_ascii_digit())
        });
        is_host(word) || is_server || (is_number && !is_year) || word.parse::<IpAddr>().is_ok()
    })
}

fn words(sentence: &str) -> impl Iterator<Item = &str> {
    sentence
        .split(|sign: char| sign.is_whitespace() || "(),;\"«»„“”".contains(sign))
        // "Domain:" is a label, and "2001:db8::7" is an address.
        .map(|word| word.strip_suffix(':').unwrap_or(word))
        .filter(|word| !word.contains(['/', '@']))
}

fn is_host(word: &str) -> bool {
    let word = word.trim_end_matches('.');
    let mut labels = word.rsplit('.');
    let is_top = labels
        .next()
        .is_some_and(|top| top.chars().count() > 1 && top.chars().all(char::is_alphabetic));
    let mut rest = labels.peekable();
    is_top
        && rest.peek().is_some()
        && rest.all(|label| {
            label.chars().count() > 1
                && label
                    .chars()
                    .all(|sign| sign.is_alphanumeric() || sign == '-')
        })
}
