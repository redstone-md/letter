//! What the open list is called, at its head and in a plan about its mail.

use letter_mail::{FolderRole, MailScope};
use rust_i18n::t;

use crate::session::Session;

impl Session {
    /// The name of the folder or place, without its mailbox.
    pub(super) fn scope_title(&self) -> String {
        let mail = &self.mail;
        match &mail.scope {
            MailScope::Role {
                account: None,
                role: FolderRole::Inbox,
            } => t!("tree.all").into_owned(),
            MailScope::Role { role, .. } => t!(format!("folder.{}", role.as_str())).into_owned(),
            MailScope::Folder(id) => mail
                .folders
                .iter()
                .find(|folder| folder.id == *id)
                .map(|folder| folder.display_name.clone())
                .unwrap_or_default(),
            MailScope::Place { .. } => t!("view.now").into_owned(),
            MailScope::Spam { .. } => t!("folder.spam").into_owned(),
            MailScope::Unread { .. } => t!("first_look.older").into_owned(),
        }
    }

    /// The same with what narrows the list: `Trash · ops@example.com`.
    pub fn list_name(&self) -> String {
        if self.is_search() {
            return t!("bulk.found", query = self.mail.query.trim()).into_owned();
        }
        let account = self.mail.account_filter.as_ref();
        let account = account.and_then(|id| self.account(id));
        let account = account.map(|account| account.address.clone());
        let names = [Some(self.scope_title()), account];
        names.into_iter().flatten().collect::<Vec<_>>().join(" · ")
    }
}
