//! What the clipboard adds to a password.

use secrecy::SecretString;

use super::provider::MailProvider;

/// The password as the server wants it. Copied ones bring line ends and
/// invisible characters along. Inside, spaces are dropped only when the
/// service writes them between the groups of its app passwords.
pub fn typed_password(text: &str, provider: Option<&MailProvider>) -> SecretString {
    let text = text.trim_matches(is_unseen);
    let joins_groups = provider.is_some_and(|it| it.shows_password_in_groups());
    if joins_groups {
        let joined: String = text.chars().filter(|it| !is_unseen(*it)).collect();
        return SecretString::from(joined);
    }
    SecretString::from(text.to_owned())
}

fn is_unseen(character: char) -> bool {
    character.is_whitespace()
        || character.is_control()
        // Zero-width and direction marks, which web pages put around text.
        || matches!(character, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}')
        || matches!(character, '\u{2060}'..='\u{2069}' | '\u{feff}')
}

#[cfg(test)]
mod tests {
    use secrecy::ExposeSecret;

    use super::*;

    #[test]
    fn only_what_the_clipboard_added_is_dropped() {
        let typed = |text, address: &str| {
            let password = typed_password(text, MailProvider::of_address(address));
            password.expose_secret().to_owned()
        };

        assert_eq!(
            typed("\u{200b}abcd efgh\u{a0}ijkl mnop\r\n", "ann@gmail.com"),
            "abcdefghijklmnop"
        );
        assert_eq!(
            typed(" abcd-efgh-ijkl-mnop\n", "ann@icloud.com"),
            "abcd-efgh-ijkl-mnop"
        );
        assert_eq!(typed("two  words\n", "ann@firm.example"), "two  words");
    }
}
