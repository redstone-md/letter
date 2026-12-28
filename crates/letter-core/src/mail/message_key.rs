use std::fmt;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{account_id::AccountId, content::MessageContent};

/// The name of a message that survives everything the server renumbers.
///
/// Cases, decisions and kept copies hold on to it, so `mail.db` can be rebuilt
/// and a folder can be renamed without losing them. Copies of one message in
/// two folders of an account share a key; the same message in two accounts has
/// two keys. The text form is stored and must never change its meaning.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct MessageKey {
    account: AccountId,
    /// `gm:<number>`, `id:<hash>` or `hd:<hash>`.
    stamp: String,
}

/// Bytes of the hash that are kept; 128 bits do not collide by accident.
const HASH_BYTES: usize = 16;

impl MessageKey {
    /// From Gmail's `X-GM-MSGID`, the strongest name there is.
    pub fn gmail(account: AccountId, message: u64) -> Self {
        Self {
            account,
            stamp: format!("gm:{message}"),
        }
    }

    /// From Message-ID, Date and From, or from the digest of the headers when
    /// the sender gave the message no id.
    pub fn of(account: AccountId, content: &MessageContent) -> Self {
        let stamp = match &content.message_id {
            Some(id) => {
                let date = content.written_at.map(|date| date.timestamp());
                let from = content.from.first().map(|from| from.email.as_str());
                let parts = [
                    id.trim(),
                    &date.map(|date| date.to_string()).unwrap_or_default(),
                    from.unwrap_or_default(),
                ];
                format!("id:{}", Self::digest(parts.join("\n").as_bytes()))
            }
            None => format!("hd:{}", content.header_digest),
        };
        Self { account, stamp }
    }

    /// The value of `MessageContent::header_digest`.
    pub fn digest(bytes: &[u8]) -> String {
        Sha256::digest(bytes)
            .iter()
            .take(HASH_BYTES)
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    pub fn account(&self) -> &AccountId {
        &self.account
    }

    /// Gmail's own number of the message; `None` for mail of other servers.
    pub fn gmail_id(&self) -> Option<u64> {
        self.stamp.strip_prefix("gm:")?.parse().ok()
    }

    /// Whether the message is told from others by its Message-ID.
    pub fn has_message_id(&self) -> bool {
        self.stamp.starts_with("id:")
    }

    /// Reads the text form.
    pub fn parse(text: &str) -> Option<Self> {
        let (stamp, account) = text.split_once('|')?;
        let is_known = ["gm:", "id:", "hd:"]
            .iter()
            .any(|kind| stamp.starts_with(kind));
        (is_known && !account.is_empty()).then(|| Self {
            account: AccountId::from_address(account),
            stamp: stamp.to_owned(),
        })
    }
}

impl fmt::Display for MessageKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}|{}", self.stamp, self.account)
    }
}

impl TryFrom<String> for MessageKey {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::parse(&text).ok_or_else(|| format!("{text} is not a message key"))
    }
}

impl From<MessageKey> for String {
    fn from(key: MessageKey) -> Self {
        key.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stored keys must be found again by every later version.
    #[test]
    fn a_key_keeps_its_stored_form() {
        let account = AccountId::from_address("ops@example.com");
        let content = MessageContent {
            message_id: Some("a@example.net".into()),
            ..MessageContent::default()
        };

        let key = MessageKey::of(account.clone(), &content);

        assert_eq!(
            key.to_string(),
            "id:d8e9c93c548f453664deed63964ff365|ops@example.com"
        );
        assert_eq!(MessageKey::parse(&key.to_string()), Some(key));
        let gmail = MessageKey::gmail(account, 7);
        assert_eq!(gmail.to_string(), "gm:7|ops@example.com");
        assert_eq!(gmail.gmail_id(), Some(7));
    }
}
