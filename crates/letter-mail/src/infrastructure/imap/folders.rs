use async_imap::types::{Name, NameAttribute};

use crate::domain::folder::FolderRole;

pub(crate) const INBOX: &str = "INBOX";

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
        // The inbox has one spelling in any case (RFC 3501, 5.1), and only the
        // top one is meant: "Old/Inbox" is an ordinary folder.
        let is_inbox = name.name().eq_ignore_ascii_case(INBOX);
        let display_name = utf7_imap::decode_utf7_imap(name.name().to_owned());
        Some(Self {
            role: match role.unwrap_or_else(|| FolderRole::guess_from_name(&display_name)) {
                _ if is_inbox => FolderRole::Inbox,
                FolderRole::Inbox => FolderRole::Other,
                role => role,
            },
            remote_name: if is_inbox { INBOX } else { name.name() }.to_owned(),
            display_name,
        })
    }
}
