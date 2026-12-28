use letter_accounts::AccountId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FolderId(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FolderRole {
    Inbox,
    Sent,
    Drafts,
    Archive,
    Spam,
    Trash,
    Other,
}

impl FolderRole {
    /// Order of the sidebar.
    pub const STANDARD: [Self; 6] = [
        Self::Inbox,
        Self::Sent,
        Self::Drafts,
        Self::Archive,
        Self::Spam,
        Self::Trash,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Inbox => "inbox",
            Self::Sent => "sent",
            Self::Drafts => "drafts",
            Self::Archive => "archive",
            Self::Spam => "spam",
            Self::Trash => "trash",
            Self::Other => "other",
        }
    }

    /// The remote name for a new folder with this role beside the existing ones.
    pub(crate) fn new_name<'a>(self, mut existing: impl Iterator<Item = &'a str>) -> String {
        // Some servers accept new folders only below the inbox.
        let prefix = existing
            .find_map(|name| {
                ["INBOX.", "INBOX/"]
                    .into_iter()
                    .find(|prefix| name.starts_with(prefix))
            })
            .unwrap_or_default();
        format!("{prefix}{}", self.default_name())
    }

    /// The name for a folder that the server does not have yet.
    pub(crate) fn default_name(self) -> &'static str {
        match self {
            Self::Inbox => "INBOX",
            Self::Sent => "Sent",
            Self::Drafts => "Drafts",
            Self::Archive => "Archive",
            Self::Spam => "Junk",
            Self::Trash => "Trash",
            Self::Other => "Other",
        }
    }

    pub fn from_key(key: &str) -> Self {
        Self::STANDARD
            .into_iter()
            .find(|role| role.as_str() == key)
            .unwrap_or(Self::Other)
    }

    /// For servers that do not announce special-use attributes (RFC 6154).
    pub fn guess_from_name(name: &str) -> Self {
        let leaf = name
            .rsplit(['/', '.'])
            .next()
            .unwrap_or(name)
            .to_lowercase();
        match leaf.as_str() {
            "inbox" => Self::Inbox,
            "sent" | "sent items" | "sent messages" | "отправленные" => Self::Sent,
            "drafts" | "черновики" => Self::Drafts,
            "archive" | "archives" | "архив" => Self::Archive,
            "spam" | "junk" | "junk e-mail" | "спам" => Self::Spam,
            "trash" | "deleted items" | "deleted messages" | "корзина" | "удаленные" => {
                Self::Trash
            }
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailFolder {
    pub id: FolderId,
    pub account: AccountId,
    /// The name as the server spells it, in modified UTF-7.
    pub remote_name: String,
    pub display_name: String,
    pub role: FolderRole,
    pub unread: u32,
}
