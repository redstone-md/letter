//! The versions of a message that only its author sees. They name the blind
//! copies, which the sent message never does.

use letter_accounts::Account;
use letter_core::Address;
use lettre::message::{
    Mailboxes,
    header::{Bcc, Headers},
};

use super::{MimeComposer, mailbox, rfc_id};
use crate::domain::{draft::Draft, error::MailError, outgoing::OutgoingMail};

/// An unfinished message for the Drafts folder. It must never be sent as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftCopy {
    /// Without angle brackets; new for every version.
    pub rfc_id: String,
    pub raw: Vec<u8>,
}

impl MimeComposer {
    /// Encodes a draft as it stands: without recipients, if there are none yet,
    /// and without the original message, if its bytes were taken out.
    pub fn draft_copy(self, account: &Account, draft: &Draft) -> Result<DraftCopy, MailError> {
        let message = Self::build(account, draft, None)?;
        Ok(DraftCopy {
            rfc_id: rfc_id(&message)?,
            raw: with_blind_copies(&message.formatted(), &draft.bcc),
        })
    }
}

impl OutgoingMail {
    /// `raw` with its `Bcc` header, for the copy on this computer. Neither the
    /// server for outgoing mail nor the Sent folder may get it.
    pub fn own_copy(&self) -> Vec<u8> {
        with_blind_copies(&self.raw, &self.blind_copies)
    }
}

fn with_blind_copies(raw: &[u8], blind_copies: &[Address]) -> Vec<u8> {
    // They were valid when the message was encoded.
    let people: Mailboxes = blind_copies
        .iter()
        .filter_map(|address| mailbox(address).ok())
        .collect();
    let mut headers = Headers::new();
    if people.iter().next().is_some() {
        headers.set(Bcc::from(people));
    }
    [headers.to_string().as_bytes(), raw].concat()
}
