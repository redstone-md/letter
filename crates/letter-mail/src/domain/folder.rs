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
            .trim()
            .to_lowercase()
            .replace('ё', "е")
            .replace('’', "'");
        NAMES
            .iter()
            .find(|(_, names)| names.contains(&leaf.as_str()))
            .map_or(Self::Other, |(role, _)| *role)
    }
}

/// What mail programs and services call their folders in English, Russian,
/// Ukrainian, Czech, Slovak and German.
const NAMES: [(FolderRole, &[&str]); 6] = [
    (FolderRole::Inbox, &["inbox"]),
    (
        FolderRole::Sent,
        &[
            "sent",
            "sent items",
            "sent mail",
            "sent messages",
            "отправленные",
            "надіслані",
            "відправлені",
            "odeslaná pošta",
            "odeslané",
            "odeslaná",
            "odeslané položky",
            "odoslaná pošta",
            "odoslané",
            "odoslané položky",
            "gesendet",
            "gesendete objekte",
            "gesendete elemente",
        ],
    ),
    (
        FolderRole::Drafts,
        &[
            "draft",
            "drafts",
            "черновики",
            "чернетки",
            "koncepty",
            "rozepsané",
            "rozepsaná pošta",
            "rozpísané",
            "entwürfe",
        ],
    ),
    (
        FolderRole::Archive,
        &["archive", "archives", "архив", "архів", "archiv", "archív"],
    ),
    (
        FolderRole::Spam,
        &[
            "spam",
            "junk",
            "junk e-mail",
            "junk email",
            "junk mail",
            "bulk mail",
            "спам",
            "нежелательная почта",
            "небажана пошта",
            "nevyžádaná pošta",
            "nevyžádané",
            "nevyžiadaná pošta",
            "spamverdacht",
            "junk-e-mail",
        ],
    ),
    (
        FolderRole::Trash,
        &[
            "trash",
            "bin",
            "deleted",
            "deleted items",
            "deleted messages",
            "корзина",
            "удаленные",
            "кошик",
            "видалені",
            "koš",
            "odpadkový koš",
            "odstraněná pošta",
            "odstraněné",
            "smazané",
            "kôš",
            "odstránené",
            "odstránená pošta",
            "papierkorb",
            "gelöscht",
            "gelöschte objekte",
            "gelöschte elemente",
        ],
    ),
];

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn czech_slovak_and_ukrainian_names_tell_what_a_folder_is_for() {
        use FolderRole::{Archive, Drafts, Other, Sent, Spam, Trash};
        for (name, role) in [
            ("INBOX.Koš", Trash),
            ("INBOX.Nevyžádaná pošta", Spam),
            ("INBOX.Odeslaná pošta", Sent),
            ("INBOX.Rozepsané", Drafts),
            ("Archiv", Archive),
            ("Kôš", Trash),
            ("Nevyžiadaná pošta", Spam),
            ("Кошик", Trash),
            ("Небажана пошта", Spam),
            ("Удалённые", Trash),
            // Folders of the user keep their own name and meaning.
            ("Košice", Other),
            ("Práce", Other),
        ] {
            assert_eq!(FolderRole::guess_from_name(name), role, "{name}");
        }
    }
}
