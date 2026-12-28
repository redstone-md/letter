//! A message from the Drafts folder, turned back into a draft.

use letter_accounts::Account;
use letter_core::{Gap, Protection};

use super::{MimeParser, headers::blind_copies};
use crate::domain::{draft::Draft, message::ReadStage};

/// A draft that another program saved.
pub(crate) struct FoundDraft {
    pub content: Draft,
    /// Nothing of the message is missing in `content`, so its copy on the server
    /// may be replaced.
    pub is_whole: bool,
}

impl FoundDraft {
    pub fn read(account: &Account, raw: &[u8]) -> Option<Self> {
        let message = MimeParser.parse(raw, None, ReadStage::Complete)?;
        let files: Vec<_> = (0..message.content.attachments.len())
            .map_while(|index| MimeParser.attached_file(raw, index))
            .collect();
        let content = message.content;
        // Files that stand alone in a draft are here, whatever the rules for
        // received mail say about them.
        let is_whole = files.len() == content.attachments.len()
            && content.gaps.iter().all(|gap| matches!(gap, Gap::File(_)))
            && content.protection == Protection::None
            && content.calendar.is_empty();
        let sender = content.from.into_iter().next();
        Some(Self {
            content: Draft {
                from: sender.filter(|from| account.identity_of(&from.email).is_some()),
                to: content.to,
                cc: content.cc,
                bcc: blind_copies(raw),
                subject: content.subject,
                body: message.body,
                html: message.html,
                // It stands in the text already, if there is one.
                signature: Some(String::new()),
                original: None,
                in_reply_to: content.in_reply_to,
                references: content.references,
                files,
            },
            is_whole,
        })
    }
}
