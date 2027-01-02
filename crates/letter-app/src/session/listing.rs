use std::{collections::HashSet, sync::Arc};

use gpui::{AppContext, Context};
use letter_mail::{FolderRole, ListFilter, MailScope};
use letter_settings::{Layout, MailMode};

use crate::command::parse;

use super::{
    ListChip, ListKey, Session,
    list_request::{FIRST_PAGE, Listed, Request, Snapshot},
};

impl Session {
    pub fn list_key(&self) -> ListKey {
        ListKey {
            mode: self.settings.mode,
            scope: self.mail.scope.clone(),
            is_search: !self.mail.query.trim().is_empty(),
            chips: self.mail.chips.clone(),
        }
    }

    pub fn list_filter(&self) -> ListFilter {
        self.mail
            .chips
            .filter(self.counting_start().map(|start| start.0))
    }

    /// Quiet mail folds only where all mailboxes stand in one list. A folder
    /// shows what its server has.
    fn folds_quiet(&self, key: &ListKey) -> bool {
        let is_overview = matches!(
            key.scope,
            MailScope::Role {
                account: None,
                role: FolderRole::Inbox
            }
        );
        let is_narrowed = key.is_search || !key.chips.is_empty();
        let is_alone = self.settings.appearance.layout == Layout::List;
        // Beside an open mail the list has no days, and folded mail would be
        // gone without a word.
        is_overview && !is_narrowed && is_alone && !self.settings.appearance.shows_quiet
    }

    pub(super) fn request(&self) -> Request {
        let key = self.list_key();
        let is_same = self.mail.listed.as_ref() == Some(&key);
        let rows = &self.mail.rows;
        Request {
            filter: self.list_filter(),
            account: self.mail.account_filter.clone(),
            search: parse(self.mail.query.trim(), self).0,
            on_servers: self
                .server_hits(&self.mail.query)
                .iter()
                .map(|it| it.id)
                .collect(),
            query: self.mail.query.trim().to_owned(),
            open_chat: self
                .mail
                .open_chat
                .as_ref()
                .map(|open| (open.chat.account.clone(), open.chat.key.clone())),
            selected: self.mail.selected,
            left_out: match key.scope {
                // A search hides nothing, wherever it was begun.
                MailScope::Unread { .. } if !self.is_search() => {
                    self.attention.board.standing_keys().into_iter().collect()
                }
                _ => Vec::new(),
            },
            unfolded: self
                .folds_quiet(&key)
                .then(|| rows.order().unfolded().clone())
                .map(|days| if is_same { days } else { HashSet::new() }),
            around: is_same.then(|| rows.id_at(self.mail.view.start)).flatten(),
            key,
        }
    }

    /// Reads the visible lists and the open conversation from the store. The
    /// interface never waits: a large mailbox would cost it several frames.
    ///
    /// Another list comes in two steps, its first page as soon as it is known.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.read_lists(false, cx);
    }

    /// The same without any act of the user.
    pub(crate) fn reload_by_itself(&mut self, cx: &mut Context<Self>) {
        self.read_lists(true, cx);
    }

    fn read_lists(&mut self, is_by_itself: bool, cx: &mut Context<Self>) {
        let request = self.request();
        let store = self.services.store.clone();
        let dispatch = self.services.dispatch.clone();
        let is_another = self.mail.listed.as_ref() != Some(&request.key);
        let is_long = !request.key.is_search && request.key.mode == MailMode::Mail;
        // A newer request replaces the task and with it the older answer.
        self.mail.reloading = Some(cx.spawn(async move |this, cx| {
            if is_another && is_long {
                let (request, store) = (request.clone(), store.clone());
                let first = cx
                    .background_spawn(async move {
                        let first = request.listed(&store, Some(FIRST_PAGE));
                        (request, first)
                    })
                    .await;
                this.update(cx, |session, cx| session.show_first(first.0, first.1, cx))
                    .ok();
            }
            let reading = cx.background_spawn(async move {
                let result = request.read(&store, &dispatch.drafts);
                (request, result)
            });
            let (request, result) = reading.await;
            this.update(cx, |session, cx| {
                session.apply(request, result, is_by_itself);
                (session.mail.reloading, session.mail.waiting) = (None, None);
                session.complete_selected(cx);
                session.read_missing(cx);
                cx.notify();
            })
            .ok();
        }));
        self.wait_for_list(cx);
        cx.notify();
    }

    /// Fills the first frame, so that the window does not open empty. The rest
    /// of a long list follows.
    pub(super) fn load_now(&mut self) {
        let request = self.request();
        let (store, drafts) = (&self.services.store, &self.services.dispatch.drafts);
        let result = request
            .listed(store, Some(FIRST_PAGE))
            .and_then(|listed| request.with(listed, store, drafts));
        self.apply(request, result, false);
    }

    pub(super) fn show_first(
        &mut self,
        request: Request,
        result: anyhow::Result<Listed>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(listed) => {
                self.show_listed(&request, listed, false);
                // The next list that is asked for has a wait of its own.
                self.mail.waiting = None;
            }
            // The whole reading fails as well, and says so.
            Err(error) => tracing::warn!(%error, "the first page was not read"),
        }
        cx.notify();
    }

    fn show_listed(&mut self, request: &Request, mut listed: Listed, is_by_itself: bool) {
        let key = &request.key;
        let is_same = self.mail.listed.as_ref() == Some(key);
        // Among unread mail the one that is open stays until the next one is,
        // or the list would jump under the pointer.
        let open = self
            .mail
            .selected
            .filter(|_| is_same && self.mail.is_reading && key.chips.has(ListChip::Unread))
            .filter(|open| self.mail.rows.position(*open).is_some())
            .filter(|open| !self.mail.moves.hides(*open));
        if !is_same {
            self.mail.rows.forget_rows();
            self.mail.view = 0..0;
            self.mail.listed = Some(key.clone());
        }
        self.mail.listed_query.clone_from(&request.query);
        if !self.mail.moves.is_empty() {
            listed.order.leave_out(|id| self.mail.moves.hides(id));
        }
        if let Some(open) = open {
            listed.order.keep(open);
        }
        self.hold_order(key, &mut listed.order, is_by_itself);
        self.mail.rows.set_order(listed.order);
        self.mail.rows.take(listed.rows);
    }

    fn apply(&mut self, request: Request, result: anyhow::Result<Snapshot>, is_by_itself: bool) {
        let snapshot = match result {
            Ok(snapshot) => snapshot,
            Err(error) => return self.report(error),
        };
        self.mail.readings += 1;
        // First the chats: the hold of a list that was opened begins with it.
        self.mail.chats = self.hold_chats(&request.key, snapshot.chats, is_by_itself);
        self.show_listed(&request, snapshot.listed, is_by_itself);
        self.mail.rows.trim(&self.mail.view, self.mail.cursor);
        self.mail.folders = snapshot.folders;
        self.mail.holdings = snapshot.stock.accounts;
        self.mail.missing = snapshot.stock.missing;
        self.mail.drafts = Arc::new(snapshot.drafts);
        if let (Some(open), Some((account, key))) = (&mut self.mail.open_chat, request.open_chat)
            && open.chat.account == account
            && open.chat.key == key
        {
            open.messages = snapshot.chat_messages;
        }
        // A mail that arrives brings its thread itself, or not at all.
        let is_here = self.mail.selected.is_some() && self.mail.arriving.is_none();
        // The user may have gone on within the conversation meanwhile.
        let thread = snapshot.thread.iter();
        let is_same = self.mail.selected == request.selected
            || thread
                .map(|it| Some(it.id))
                .any(|id| id == self.mail.selected);
        if is_here && is_same {
            self.mail.thread = Arc::new(snapshot.thread);
        }
    }
}
