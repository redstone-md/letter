//! What would happen to many messages, in words.

use std::sync::Arc;

use letter_accounts::AccountId;
use letter_mail::{FolderRole, MailChange, MessageId};
use rust_i18n::t;

use crate::shared::plural::plural;

/// Something that would happen to many messages, or to some for ever.
#[derive(Debug, Clone)]
pub struct Question {
    pub change: MailChange,
    pub ids: Arc<Vec<MessageId>>,
    /// Where the mail goes, for a folder without a role.
    pub target: Option<String>,
    /// Whose mail it is. Read only for what cannot be undone.
    pub accounts: Vec<AccountId>,
}

impl Question {
    /// The name of the texts about it, below `bulk`.
    fn topic(&self) -> &'static str {
        match self.change {
            MailChange::Seen(true) => "seen",
            MailChange::Seen(false) => "unseen",
            MailChange::Flagged(_) => "starred",
            MailChange::Move(FolderRole::Archive) => "archive",
            MailChange::Move(FolderRole::Trash) => "trash",
            MailChange::Move(_) | MailChange::MoveTo(_) => "move",
            MailChange::Delete => "erase",
        }
    }

    fn words(&self, form: &str) -> String {
        let count = plural("list.of_mail", self.ids.len() as u64);
        let key = format!("list.many.{form}.{}", self.topic());
        t!(key, count = count, folder = self.folder()).into_owned()
    }

    fn folder(&self) -> String {
        match (&self.target, &self.change) {
            (Some(name), _) => name.clone(),
            (None, MailChange::Move(role)) => t!(format!("folder.{}", role.as_str())).into_owned(),
            _ => String::new(),
        }
    }

    /// `Move 641 mails to the archive?`
    pub fn asks(&self) -> String {
        self.words("ask")
    }

    /// The word on the button.
    pub fn verb(&self) -> String {
        self.words("verb")
    }

    pub fn done(&self) -> String {
        self.words("done")
    }

    pub fn is_final(&self) -> bool {
        self.change == MailChange::Delete
    }

    /// The mailbox that loses mail for ever, or how many do.
    pub fn whose(&self) -> Option<String> {
        let account = match self.accounts.as_slice() {
            [] => return None,
            [account] => account.as_str().to_owned(),
            several => plural("list.many.several", several.len() as u64),
        };
        Some(t!("list.many.for_ever", account = account).into_owned())
    }
}
