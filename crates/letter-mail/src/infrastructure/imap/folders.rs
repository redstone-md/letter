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
    /// The folders that have to be read to know every message.
    pub fn all_of(names: &[Name], is_gmail: bool) -> Vec<Self> {
        // Archived mail, and mail that a filter keeps out of the inbox, stands
        // only in Gmail's "All Mail". The user can hide that folder.
        let needs_all = is_gmail
            && names
                .iter()
                .any(|name| name.attributes().contains(&NameAttribute::All));
        names
            .iter()
            .filter_map(|name| Self::from_listing(name, needs_all))
            .collect()
    }

    /// `None` for containers without messages and for virtual folders that only
    /// repeat what others hold.
    fn from_listing(name: &Name, needs_all: bool) -> Option<Self> {
        let mut role = None;
        for attribute in name.attributes() {
            match attribute {
                // Mail that leaves the inbox stays there: it is Gmail's archive.
                NameAttribute::All if needs_all => role = Some(FolderRole::Archive),
                NameAttribute::NoSelect | NameAttribute::All | NameAttribute::Flagged => {
                    return None;
                }
                NameAttribute::Extension(other)
                    if needs_all && other.eq_ignore_ascii_case("\\Important") =>
                {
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
                // A label of that name is one like any other there.
                FolderRole::Archive if needs_all && role.is_none() => FolderRole::Other,
                FolderRole::Inbox => FolderRole::Other,
                role => role,
            },
            remote_name: if is_inbox { INBOX } else { name.name() }.to_owned(),
            display_name,
        })
    }
}
