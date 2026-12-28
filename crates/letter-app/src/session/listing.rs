use std::collections::{HashMap, HashSet};

use gpui::{AppContext, Context};
use letter_accounts::AccountId;
use letter_attention::MessageKey;
use letter_mail::{Chat, MailFolder, MailScope, MailStore, Message, MessageId, MessageSummary};
use letter_settings::MailMode;

use super::{Holdings, RowFacts, Session, holdings::read_holdings, row_facts::read_facts};

/// Rows kept in memory for lists. Older mail is reached by searching.
const LIST_LIMIT: usize = 1000;

/// Which list is on screen. When it changes, the list starts from the top.
#[derive(Debug, Clone, PartialEq)]
pub struct ListKey {
    pub mode: MailMode,
    pub scope: MailScope,
    pub is_search: bool,
}

/// What has to be read from the store.
struct Request {
    key: ListKey,
    account: Option<AccountId>,
    query: String,
    open_chat: Option<(AccountId, String)>,
    selected: Option<MessageId>,
    /// Older unread mail that stands on Now is not listed a second time.
    left_out: HashSet<MessageKey>,
}

struct Snapshot {
    folders: Vec<MailFolder>,
    holdings: HashMap<AccountId, Holdings>,
    messages: Vec<MessageSummary>,
    is_cut: bool,
    facts: HashMap<MessageId, RowFacts>,
    chats: Vec<Chat>,
    chat_messages: Vec<Message>,
    thread: Vec<Message>,
}

impl Request {
    fn read(&self, store: &MailStore) -> anyhow::Result<Snapshot> {
        let account = self.account.as_ref();
        let (mut messages, mut chats) = (Vec::new(), Vec::new());
        // Only the list on screen is read; switching modes reloads.
        if self.key.mode == MailMode::Messenger {
            let query = self.query.to_lowercase();
            chats = store.chats(account, LIST_LIMIT)?;
            chats.retain(|chat| {
                chat.title.to_lowercase().contains(&query) || chat.key.contains(&query)
            });
        } else if self.key.is_search {
            messages = store.search(account, &self.query, LIST_LIMIT)?;
        } else {
            messages = store.list(&self.key.scope, LIST_LIMIT)?;
        }
        let folders = store.folders(None)?;
        let is_cut = messages.len() == LIST_LIMIT;
        messages.retain(|message| !self.left_out.contains(&message.key));
        Ok(Snapshot {
            holdings: read_holdings(store, &folders)?,
            folders,
            is_cut,
            facts: read_facts(store, &messages)?,
            messages,
            chats,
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

impl Session {
    fn request(&self) -> Request {
        let query = self.mail.query.trim().to_owned();
        Request {
            key: ListKey {
                mode: self.settings.mode,
                scope: self.mail.scope.clone(),
                is_search: !query.is_empty(),
            },
            account: self.mail.account_filter.clone(),
            query,
            open_chat: self
                .mail
                .open_chat
                .as_ref()
                .map(|open| (open.chat.account.clone(), open.chat.key.clone())),
            selected: self.mail.selected,
            left_out: match self.mail.scope {
                MailScope::Unread { .. } if !self.is_unread_only() => {
                    self.attention.board.standing_keys()
                }
                _ => HashSet::new(),
            },
        }
    }

    /// Reads the visible lists and the open conversation from the store. The
    /// interface never waits: a large mailbox would cost it several frames.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let request = self.request();
        let store = self.services.store.clone();
        let reading = cx.background_spawn(async move {
            let result = request.read(&store);
            (request, result)
        });
        // A newer request replaces the task and with it the older answer.
        self.mail.reloading = Some(cx.spawn(async move |this, cx| {
            let (request, result) = reading.await;
            this.update(cx, |session, cx| {
                session.apply(request, result);
                session.complete_selected(cx);
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    /// Fills the first frame of the demo, whose mail lies in memory.
    pub(super) fn load_now(&mut self) {
        let request = self.request();
        let result = request.read(&self.services.store);
        self.apply(request, result);
    }

    /// Among unread mail the one that is open stays until the next one is, or
    /// the list would jump under the pointer.
    fn keep_open_row(&self, key: &ListKey, snapshot: &mut Snapshot) {
        let is_same = self.mail.listed.as_ref() == Some(key);
        let open = self.mail.selected.filter(|_| self.mail.is_reading);
        let Some(open) = open.filter(|_| is_same && self.is_unread_only()) else {
            return;
        };
        let rows = &mut snapshot.messages;
        let place = rows.partition_point(|row| row.id > open);
        let was = self.mail.messages.iter().find(|row| row.id == open);
        if let Some(was) = was.filter(|_| rows.get(place).is_none_or(|row| row.id != open)) {
            let mut row = was.clone();
            row.state.seen = true;
            snapshot
                .facts
                .extend(self.mail.facts.get(&open).map(|facts| (open, *facts)));
            rows.insert(place, row);
        }
    }

    fn apply(&mut self, request: Request, result: anyhow::Result<Snapshot>) {
        let mut snapshot = match result {
            Ok(snapshot) => snapshot,
            Err(error) => return self.report(error),
        };
        self.mail.readings += 1;
        self.keep_open_row(&request.key, &mut snapshot);
        self.mail.is_cut = snapshot.is_cut;
        snapshot
            .messages
            .retain(|message| !self.mail.moves.hides(message.id));
        self.mail.folders = snapshot.folders;
        self.mail.holdings = snapshot.holdings;
        self.mail.messages = snapshot.messages;
        self.mail.facts = snapshot.facts;
        self.mail.chats = snapshot.chats;
        self.mail.listed = Some(request.key);
        if let (Some(open), Some((account, key))) = (&mut self.mail.open_chat, request.open_chat)
            && open.chat.account == account
            && open.chat.key == key
        {
            open.messages = snapshot.chat_messages;
        }
        if self.mail.selected.is_some() && self.mail.selected == request.selected {
            self.mail.thread = snapshot.thread;
        }
    }
}
