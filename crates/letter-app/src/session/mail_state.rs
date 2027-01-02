use std::{
    collections::{HashMap, HashSet},
    ops::Range,
    sync::Arc,
};

use gpui::Task;
use letter_accounts::AccountId;
use letter_mail::{
    Chat, FolderId, FolderRole, ListedDraft, MailFolder, MailScope, Message, MessageId,
};

use super::{
    Arriving, Downloads, Holdings, ListChips, ListKey, MailRows, list_hold::ListHold, moves::Moves,
    standpoint::Standpoint,
};
use crate::shared::patience::LongWait;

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
    pub(super) before_search: Option<Standpoint>,
    /// Folders of every account.
    pub folders: Vec<MailFolder>,
    /// What is here of every account.
    pub holdings: HashMap<AccountId, Holdings>,
    /// Messages that a folder has on its server and that are not here yet.
    pub missing: HashMap<FolderId, u64>,
    /// The messages of the list on screen.
    pub rows: MailRows,
    pub(super) hold: ListHold,
    /// The rows on the screen, by position.
    pub view: Range<usize>,
    /// What narrows the list.
    pub chips: ListChips,
    pub chats: Vec<Chat>,
    /// Unfinished letters of all accounts, the one changed last first.
    pub drafts: Arc<Vec<ListedDraft>>,
    /// The list `rows` or `chats` belong to.
    pub listed: Option<ListKey>,
    /// The words that it was searched with. The key only says that it was.
    pub(super) listed_query: String,
    /// The highlighted row, which keyboard shortcuts act on.
    pub cursor: Option<MessageId>,
    pub selected: Option<MessageId>,
    /// Set while the selected message is read from the store. Its thread is
    /// empty then.
    pub arriving: Option<Arriving>,
    /// False while the reader slides away with the last message still in it.
    pub is_reading: bool,
    /// The thread of the selected message, oldest first.
    /// Shared, because a page that scrolls takes it for every frame.
    pub thread: Arc<Vec<Message>>,
    /// Grows whenever the lists were read again, also when they look the same:
    /// more may be known of the mail in them.
    pub readings: u64,
    pub open_chat: Option<OpenChat>,
    /// The chat that is read to be opened.
    pub(super) opening: Option<(Chat, Task<()>)>,
    pub downloading: Downloads,
    /// Lost messages on their way back into the inbox. A second copy must not
    /// follow, also not until the first one was read there.
    pub restored: HashSet<MessageId>,
    /// Those of them that are not there yet.
    pub restoring: HashSet<MessageId>,
    /// Large messages whose rest was asked for since the start.
    pub(super) completed: HashSet<MessageId>,
    /// Messages already gone from the lists while the server still moves them.
    pub moves: Moves,
    /// Set while the lists are read.
    pub(super) reloading: Option<Task<()>>,
    /// How long another list than the one that is here is waited for.
    pub(super) waiting: Option<LongWait>,
    /// Reads more rows of the list.
    pub(super) paging: Option<Task<()>>,
    /// Waits until the open mail counts as read.
    pub(super) looking: Option<Task<()>>,
}

impl MailState {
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
            folders: Vec::new(),
            holdings: HashMap::new(),
            missing: HashMap::new(),
            rows: MailRows::default(),
            hold: ListHold::default(),
            view: 0..0,
            chips: ListChips::default(),
            chats: Vec::new(),
            drafts: Arc::default(),
            listed: None,
            listed_query: String::new(),
            cursor: None,
            selected: None,
            arriving: None,
            is_reading: false,
            thread: Arc::default(),
            readings: 0,
            open_chat: None,
            opening: None,
            downloading: Downloads::default(),
            restored: HashSet::new(),
            restoring: HashSet::new(),
            completed: HashSet::new(),
            moves: Moves::default(),
            reloading: None,
            waiting: None,
            paging: None,
            looking: None,
        }
    }
}
