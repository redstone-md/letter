//! The versions of a message that only its author sees. They name the blind
//! copies, which the sent message never does.

use letter_accounts::Account;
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
        let blind_copies: Mailboxes = draft.bcc.iter().map(mailbox).collect::<Result<_, _>>()?;
        Ok(DraftCopy {
            rfc_id: rfc_id(&message)?,
            raw: with_blind_copies(&message.formatted(), blind_copies),
        })
    }
}

impl OutgoingMail {
    /// `raw` with its `Bcc` header, for the copy on this computer. Neither the
    /// server for outgoing mail nor the Sent folder may get it.
    pub fn own_copy(&self) -> Vec<u8> {
        // They were valid when the message was encoded.
        let valid = self.blind_copies.iter().flat_map(mailbox);
        with_blind_copies(&self.raw, valid.collect())
    }
}

fn with_blind_copies(raw: &[u8], people: Mailboxes) -> Vec<u8> {
    let mut headers = Headers::new();
    if people.iter().next().is_some() {
        headers.set(Bcc::from(people));
    }
    [headers.to_string().as_bytes(), raw].concat()
}
