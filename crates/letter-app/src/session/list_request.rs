//! What a list needs from the store, read away from the interface.

use std::collections::HashSet;

use chrono::NaiveDate;
use letter_accounts::AccountId;
use letter_attention::MessageKey;
use letter_core::{Place, fold};
use letter_mail::{
    Chat, Drafts, ListFilter, ListedDraft, MailFolder, MailScope, MailStore, Message, MessageId,
    SearchQuery,
};
use letter_settings::MailMode;

use super::{
    ListChips, MailRow, Order, Session,
    holdings::{Stock, read_holdings},
    row_facts::read_rows,
};

/// Results of a search that are listed. More words find the others.
pub const FOUND_LIMIT: usize = 1000;
/// Chats that are listed.
const CHAT_LIMIT: usize = 1000;
/// Drafts of other programs that are listed.
const DRAFT_LIMIT: usize = 500;
/// Rows of a list that comes on the screen, before the order of all is known.
pub(super) const FIRST_PAGE: usize = 100;

/// Which list is on screen. When it changes, the list starts from the top.
#[derive(Debug, Clone, PartialEq)]
pub struct ListKey {
    pub mode: MailMode,
    pub scope: MailScope,
    pub is_search: bool,
    pub chips: ListChips,
}

/// What has to be read from the store.
#[derive(Clone)]
pub(super) struct Request {
    pub key: ListKey,
    pub filter: ListFilter,
    pub account: Option<AccountId>,
    pub query: String,
    /// The same for the list of mails, which knows its own accounts.
    pub search: SearchQuery,
    /// What servers named for it.
    pub on_servers: Vec<MessageId>,
    pub open_chat: Option<(AccountId, String)>,
    pub selected: Option<MessageId>,
    /// Older unread mail that stands on Now is not listed a second time.
    pub left_out: Vec<MessageKey>,
    /// Quiet mail folds to one line for each day, but not on these.
    pub unfolded: Option<HashSet<NaiveDate>>,
    /// The row at the top of the screen, whose surroundings are read again.
    pub around: Option<MessageId>,
}

/// The order of the messages with the rows on the screen.
pub(super) struct Listed {
    pub order: Order,
    pub rows: Vec<MailRow>,
}

pub(super) struct Snapshot {
    pub listed: Listed,
    pub folders: Vec<MailFolder>,
    pub stock: Stock,
    pub chats: Vec<Chat>,
    pub drafts: Vec<ListedDraft>,
    pub chat_messages: Vec<Message>,
    pub thread: Vec<Message>,
}

impl Request {
    /// The newest rows, or the whole order with the rows that are in sight.
    pub fn listed(&self, store: &MailStore, limit: Option<usize>) -> anyhow::Result<Listed> {
        if self.key.mode == MailMode::Messenger {
            return Ok(Listed {
                order: Order::default(),
                rows: Vec::new(),
            });
        }
        let (scope, filter) = (&self.key.scope, &self.filter);
        let mut ids = if self.key.is_search {
            let found = store.find(&self.search, FOUND_LIMIT)?.messages;
            let mut ids: Vec<_> = found.iter().map(|message| message.id).collect();
            if !self.on_servers.is_empty() {
                let others = store.outlines_of(&self.on_servers)?.messages;
                ids.extend(others.iter().map(|outline| outline.id));
                ids.sort_unstable_by(|one, other| other.cmp(one));
                ids.dedup();
            }
            ids
        } else {
            store.list_ids(scope, filter, limit)?
        };
        for key in &self.left_out {
            let copies = store.ids_of(key)?;
            ids.retain(|id| !copies.contains(id));
        }
        let quiet = match &self.unfolded {
            Some(_) => {
                let quiet = ListFilter {
                    place: Some(Place::Quiet),
                    ..filter.clone()
                };
                let mut quiet = store.list_ids(scope, &quiet, limit)?;
                // The first page of quiet mail reaches further back.
                quiet.retain(|id| limit.is_none() || Some(id) >= ids.last());
                quiet
            }
            None => Vec::new(),
        };
        let unfolded = self.unfolded.clone().unwrap_or_default();
        let is_whole = limit.is_none() || self.key.is_search;
        let order = Order::new(ids, quiet, unfolded, is_whole);
        let top = self.around.map_or(0, |id| {
            let ids = order.shown();
            ids.partition_point(|other| *other > id)
        });
        let in_sight = Session::surroundings(&(top..top + 1), order.shown().len());
        Ok(Listed {
            rows: read_rows(store, &order.shown()[in_sight])?,
            order,
        })
    }

    pub fn read(&self, store: &MailStore, drafts: &Drafts) -> anyhow::Result<Snapshot> {
        self.with(self.listed(store, None)?, store, drafts)
    }

    pub fn with(
        &self,
        listed: Listed,
        store: &MailStore,
        drafts: &Drafts,
    ) -> anyhow::Result<Snapshot> {
        let mut chats = Vec::new();
        // Only the list on screen is read; switching modes reloads.
        if self.key.mode == MailMode::Messenger {
            let query = fold(&self.query);
            chats = store.chats(self.account.as_ref(), CHAT_LIMIT)?;
            chats.retain(|chat| fold(&chat.title).contains(&*query) || chat.key.contains(&*query));
        }
        let folders = store.folders(None)?;
        Ok(Snapshot {
            listed,
            stock: read_holdings(store, &folders)?,
            folders,
            chats,
            // Without them the mail is still readable.
            drafts: drafts.list(DRAFT_LIMIT).unwrap_or_else(|error| {
                tracing::warn!("the drafts cannot be listed: {error}");
                Vec::new()
            }),
            chat_messages: match &self.open_chat {
                Some((account, key)) => store.chat(account, key)?,
                None => Vec::new(),
            },
            thread: match self.selected {
                Some(id) => load_thread(store, id)?,
                None => Vec::new(),
            },
        })
    }
}

/// Spam and trash are left out of threads, so a message opened from those
/// folders is shown alone.
pub(super) fn load_thread(store: &MailStore, id: MessageId) -> anyhow::Result<Vec<Message>> {
    let message = store.message(id)?;
    let thread = store.thread(&message.account, &message.thread_key)?;
    let contains_selected = thread.iter().any(|other| other.rfc_id == message.rfc_id);
    Ok(if contains_selected {
        thread
    } else {
        vec![message]
    })
}
