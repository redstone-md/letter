//! What the answers of a mail server mean for the message.

use std::error::Error as _;

use letter_accounts::Credential;
use lettre::transport::smtp::Error;

use super::super::discretion::without_secret;
use crate::domain::outgoing::{Refused, SendResult};

/// Words with which servers refuse the address in From, whenever they do so.
/// Postfix, Exchange and the enhanced codes of RFC 3463 and of Exchange.
const SENDER_WORDS: [&str; 6] = [
    "sender address rejected",
    "sendasdenied",
    "send as this sender",
    "5.7.60",
    "5.1.7",
    "5.1.8",
];

/// "Message size exceeds the limit" (RFC 1870, RFC 3463).
const SIZE_WORDS: [&str; 2] = ["5.3.4", "5.2.3"];

/// A step of the conversation that did not succeed.
#[derive(Debug)]
pub(super) struct Fault {
    /// The number of the answer, when there was one.
    code: Option<u16>,
    /// Refused before anything was sent, because the server lacks something.
    is_unable: bool,
    words: String,
}

impl Fault {
    pub fn silence() -> Self {
        Self::unexpected("the server did not answer in time")
    }

    pub fn unexpected(words: &str) -> Self {
        Self {
            code: None,
            is_unable: false,
            words: words.to_owned(),
        }
    }

    /// Whether the server gave a number, so that it knows what it does.
    pub fn is_answer(&self) -> bool {
        self.code.is_some()
    }

    /// The words without the secret that was sent.
    pub fn without(self, credential: &Credential) -> Self {
        Self {
            words: without_secret(&self.words, credential),
            ..self
        }
    }

    /// Before the login: whatever happened, it may be different later.
    pub fn at_start(self) -> SendResult {
        SendResult::NotNow { reason: self.words }
    }

    pub fn at_login(self) -> SendResult {
        if self.is_permanent() || self.is_unable {
            return self.refused(Refused::Password);
        }
        self.at_start()
    }

    pub fn at_sender(self, sender: &str) -> SendResult {
        match self.code {
            _ if !self.is_permanent() => self.at_start(),
            Some(530) => self.refused(Refused::Password),
            Some(552) => self.refused(Refused::TooLarge),
            _ if self.says(&SIZE_WORDS) => self.refused(Refused::TooLarge),
            _ => self.refused(Refused::Sender(sender.to_owned())),
        }
    }

    /// Many servers judge the sender only here (Postfix does by default).
    pub fn at_recipient(self, recipient: &str, sender: &str) -> SendResult {
        if !self.is_permanent() {
            return self.at_start();
        }
        let names_sender = self.names(sender) && !self.names(recipient);
        let what = if self.says(&SENDER_WORDS) || names_sender {
            Refused::Sender(sender.to_owned())
        } else if self.says(&SIZE_WORDS) {
            Refused::TooLarge
        } else {
            Refused::Recipient(recipient.to_owned())
        };
        self.refused(what)
    }

    pub fn at_text(self, sender: &str) -> SendResult {
        if !self.is_permanent() {
            return self.at_start();
        }
        let what = if self.says(&SENDER_WORDS) {
            Refused::Sender(sender.to_owned())
        } else if self.code == Some(552) || self.says(&SIZE_WORDS) {
            Refused::TooLarge
        } else {
            Refused::Message
        };
        self.refused(what)
    }

    /// The whole text went out, and nobody knows what became of it.
    pub fn after_text(self) -> SendResult {
        SendResult::Unclear { reason: self.words }
    }

    fn is_permanent(&self) -> bool {
        self.code.is_some_and(|code| code >= 500)
    }

    fn says(&self, words: &[&str]) -> bool {
        let text = self.words.to_lowercase();
        words.iter().any(|word| text.contains(word))
    }

    fn names(&self, address: &str) -> bool {
        self.says(&[&address.to_lowercase()])
    }

    fn refused(self, what: Refused) -> SendResult {
        SendResult::Refused {
            what,
            reason: self.words,
        }
    }
}

impl From<Error> for Fault {
    fn from(error: Error) -> Self {
        let code = error.status().map(u16::from);
        // With a number, the library wraps the words of the server into its own.
        let words = match (code, error.source()) {
            (Some(_), Some(answer)) => answer.to_string(),
            _ => error.to_string(),
        };
        Self {
            code,
            is_unable: error.is_client(),
            words,
        }
    }
}
