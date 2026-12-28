use std::collections::{HashMap, HashSet};

use gpui::Task;
use letter_accounts::AccountId;
use letter_mail::{Chat, FolderRole, MailFolder, MailScope, Message, MessageId, MessageSummary};

use super::ListKey;

pub struct OpenChat {
    pub chat: Chat,
    pub messages: Vec<Message>,
}

/// What the mail and messenger views show.
pub struct MailState {
    /// `None` shows every account together.
    pub account_filter: Option<AccountId>,
    pub scope: MailScope,
    pub query: String,
    /// Folders of every account.
    pub folders: Vec<MailFolder>,
    pub messages: Vec<MessageSummary>,
    pub chats: Vec<Chat>,
    /// The list `messages` or `chats` belong to.
    pub listed: Option<ListKey>,
    /// The highlighted row, which keyboard shortcuts act on.
    pub cursor: Option<MessageId>,
    pub selected: Option<MessageId>,
    /// False while the reader slides away with the last message still in it.
    pub is_reading: bool,
    /// The thread of the selected message, oldest first.
    pub thread: Vec<Message>,
    pub open_chat: Option<OpenChat>,
    /// Downloads in progress, by message.
    pub downloading: HashMap<MessageId, usize>,
    /// Large messages whose rest was asked for since the start.
    pub(super) completed: HashSet<MessageId>,
    /// Messages already gone from the lists while the server still moves them.
    pub(super) leaving: HashSet<MessageId>,
    pub(super) reloading: Option<Task<()>>,
}

impl Default for MailState {
    /// The inboxes of all accounts, not read yet.
    fn default() -> Self {
        Self {
            account_filter: None,
            scope: MailScope::Role {
                account: None,
                role: FolderRole::Inbox,
            },
            query: String::new(),
            folders: Vec::new(),
            messages: Vec::new(),
            chats: Vec::new(),
            listed: None,
            cursor: None,
            selected: None,
            is_reading: false,
            thread: Vec::new(),
            open_chat: None,
            downloading: HashMap::new(),
            completed: HashSet::new(),
            leaving: HashSet::new(),
            reloading: None,
        }
    }
}
