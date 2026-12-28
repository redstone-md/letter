//! Names of servers and domains inside a sentence.

/// Whether a word is a host name such as "api.example.com" and no link.
pub(crate) fn names_address(sentence: &str) -> bool {
    sentence
        .split(|sign: char| sign.is_whitespace() || "(),;:\"«»„“”".contains(sign))
        .filter(|word| !word.contains(['/', '@']))
        .any(is_host)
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
