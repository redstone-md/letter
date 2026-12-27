use async_imap::types::{Name, NameAttribute};

use crate::domain::folder::FolderRole;

/// A folder as the server lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RemoteFolder {
    pub remote_name: String,
    pub display_name: String,
    pub role: FolderRole,
}

impl RemoteFolder {
    /// `None` for containers without messages and for virtual folders, such as
    /// Gmail's "All Mail", that repeat what other folders hold.
    pub fn from_listing(name: &Name) -> Option<Self> {
        let mut role = None;
        for attribute in name.attributes() {
            match attribute {
                NameAttribute::NoSelect | NameAttribute::All | NameAttribute::Flagged => {
                    return None;
                }
                NameAttribute::Sent => role = Some(FolderRole::Sent),
                NameAttribute::Drafts => role = Some(FolderRole::Drafts),
                NameAttribute::Archive => role = Some(FolderRole::Archive),
                NameAttribute::Junk => role = Some(FolderRole::Spam),
                NameAttribute::Trash => role = Some(FolderRole::Trash),
                _ => {}
            }
        }
        let display_name = utf7_imap::decode_utf7_imap(name.name().to_owned());
        Some(Self {
            role: role.unwrap_or_else(|| FolderRole::guess_from_name(&display_name)),
            remote_name: name.name().to_owned(),
            display_name,
        })
    }
}
