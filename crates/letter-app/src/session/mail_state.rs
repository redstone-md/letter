use std::{
    collections::{HashMap, HashSet},
    ops::Range,
    sync::Arc,
};

use gpui::Task;
use letter_accounts::AccountId;
use letter_mail::{Chat, FolderRole, ListedDraft, MailFolder, MailScope, Message, MessageId};

use super::{Holdings, ListChips, ListKey, MailRows, moves::Moves};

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
    /// The messages of the list on screen.
    pub rows: MailRows,
    /// The rows on the screen, by position.
    pub view: Range<usize>,
    /// What narrows the list.
    pub chips: ListChips,
    pub chats: Vec<Chat>,
    /// Unfinished letters of all accounts, the one changed last first.
    pub drafts: Arc<Vec<ListedDraft>>,
    /// The list `rows` or `chats` belong to.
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
    pub moves: Moves,
    pub(super) reloading: Option<Task<()>>,
    /// Reads more rows of the list.
    pub(super) paging: Option<Task<()>>,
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
            rows: MailRows::default(),
            view: 0..0,
            chips: ListChips::default(),
            chats: Vec::new(),
            drafts: Arc::default(),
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
            paging: None,
        }
    }
}
