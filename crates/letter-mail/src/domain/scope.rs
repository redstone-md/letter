use letter_accounts::AccountId;

use super::folder::{FolderId, FolderRole};

/// Which messages a list shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MailScope {
    /// The folder with this role, in one account or in all of them.
    Role {
        account: Option<AccountId>,
        role: FolderRole,
    },
    Folder(FolderId),
}
