//! Servers may repeat a refused login. Their words are shown and logged, so
//! the secret is taken out of them first.

use base64::{Engine, engine::general_purpose::STANDARD};
use letter_accounts::Credential;
use secrecy::ExposeSecret;

const GONE: &str = "…";
/// Shorter words are more often words than codes.
const SHORTEST_CODE: usize = 8;

/// The words without the secret, whether it stands there as it is, escaped for
/// IMAP or encoded for SMTP.
pub(super) fn without_secret(words: &str, credential: &Credential) -> String {
    let (Credential::Password(secret) | Credential::AccessToken(secret)) = credential;
    let secret = secret.expose_secret();
    if secret.is_empty() {
        return words.to_owned();
    }
    let escaped = secret.replace('\\', r"\\").replace('"', "\\\"");
    let words = words.replace(&escaped, GONE).replace(secret, GONE);
    let in_code = |character: char| character.is_ascii_alphanumeric() || "+/=".contains(character);
    let mut clean = String::with_capacity(words.len());
    for part in words.split_inclusive(|character| !in_code(character)) {
        let code = part.trim_end_matches(|character| !in_code(character));
        let holds_secret = code.len() >= SHORTEST_CODE
            && STANDARD.decode(code).is_ok_and(|bytes| {
                let mut places = bytes.windows(secret.len());
                places.any(|place| place == secret.as_bytes())
            });
        if holds_secret {
            clean.push_str(GONE);
            clean.push_str(&part[code.len()..]);
        } else {
            clean.push_str(part);
        }
    }
    clean
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_is_found_in_every_form_that_was_sent() {
        let secret = Credential::Password(r#"pa"ss\word"#.to_owned().into());
        let plain = STANDARD.encode("\0mira\0pa\"ss\\word");
        let alone = STANDARD.encode(r#"pa"ss\word"#);
        for (said, shown) in [
            (r#"no: pa"ss\word!"#.to_owned(), "no: …!"),
            (
                r#"LOGIN "mira" "pa\"ss\\word" failed"#.to_owned(),
                r#"LOGIN "mira" "…" failed"#,
            ),
            (
                format!("AUTH PLAIN {plain} refused"),
                "AUTH PLAIN … refused",
            ),
            (format!("535 <{alone}>"), "535 <…>"),
            ("authentication failed".to_owned(), "authentication failed"),
        ] {
            assert_eq!(without_secret(&said, &secret), shown);
        }
    }
}
