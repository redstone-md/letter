use std::collections::{HashMap, HashSet};

use gpui::Task;
use letter_accounts::AccountId;
use letter_mail::{
    Chat, FolderId, FolderRole, MailFolder, MailScope, Message, MessageId, MessageSummary,
};

use super::{Holdings, ListKey, RowFacts, moves::Moves, searching::Standpoint};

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
    /// Where the search began, to go back there.
    /// The words that `messages` were found for.
    pub(super) found_for: String,
    /// Enter was pressed before the search had ended.
    pub(super) opens_first: bool,
    pub(super) before_search: Option<Standpoint>,
    /// Folders of every account.
    pub folders: Vec<MailFolder>,
    /// What is here of every account.
    pub holdings: HashMap<AccountId, Holdings>,
    /// Messages that a folder has on its server and that are not here yet.
    pub missing: HashMap<FolderId, u64>,
    pub messages: Vec<MessageSummary>,
    /// Of the messages that were analysed.
    pub facts: HashMap<MessageId, RowFacts>,
    /// There is more mail than `messages`.
    pub is_cut: bool,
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
    /// Grows whenever the lists were read again, also when they look the same:
    /// more may be known of the mail in them.
    pub readings: u64,
    pub open_chat: Option<OpenChat>,
    /// Downloads in progress, by message.
    pub downloading: HashMap<MessageId, usize>,
    /// Lost messages on their way back into the inbox. A second copy must not
    /// follow, also not until the first one was read there.
    pub restored: HashSet<MessageId>,
    /// Large messages whose rest was asked for since the start.
    pub(super) completed: HashSet<MessageId>,
    /// Messages already gone from the lists while the server still moves them.
    pub(super) moves: Moves,
    pub(super) reloading: Option<Task<()>>,
    /// Waits until the open mail counts as read.
    pub(super) looking: Option<Task<()>>,
}

impl MailState {
    /// Drafts of all accounts.
    pub fn drafts(&self) -> u64 {
        self.holdings.values().map(|held| held.drafts).sum()
    }

    /// Messages of these folders that are still on their way here.
    pub fn missing_in(&self, is_meant: impl Fn(&MailFolder) -> bool) -> u64 {
        let folders = self.folders.iter().filter(|folder| is_meant(folder));
        folders.filter_map(|it| self.missing.get(&it.id)).sum()
    }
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
            before_search: None,
            found_for: String::new(),
            opens_first: false,
            folders: Vec::new(),
            holdings: HashMap::new(),
            missing: HashMap::new(),
            messages: Vec::new(),
            facts: HashMap::new(),
            is_cut: false,
            chats: Vec::new(),
            listed: None,
            cursor: None,
            selected: None,
            is_reading: false,
            thread: Vec::new(),
            readings: 0,
            open_chat: None,
            downloading: HashMap::new(),
            restored: HashSet::new(),
            completed: HashSet::new(),
            moves: Moves::default(),
            reloading: None,
            looking: None,
        }
    }
}
