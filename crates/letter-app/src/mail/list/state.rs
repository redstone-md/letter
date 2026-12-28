//! What the user ticked in the list, and what was asked about it.

use std::sync::Arc;

use gpui::{AppContext, Context};
use letter_mail::{FolderRole, ListFilter, MailScope, MessageId};
use rust_i18n::t;

use super::selection::Selection;
use crate::session::{ListKey, Page, Session};

/// Other mail of the sender of the ticked mail, in the same list.
#[derive(Debug, Clone)]
pub struct Alike {
    address: String,
    pub name: String,
    pub ids: Arc<Vec<MessageId>>,
}

/// `Session::area::<ListState>()`.
#[derive(Clone, Default)]
pub struct ListState {
    selection: Selection,
    /// The list that the selection belongs to. Another one has none.
    pub(super) of: Option<ListKey>,
    alike: Option<Alike>,
    /// What waits for a yes.
    pub(super) question: Option<super::question::Question>,
    /// Mail for which a folder is being chosen.
    pub(super) moving: Option<Arc<Vec<MessageId>>>,
}

impl ListState {
    /// A short selection stands on the screen; one word about "all" is enough
    /// for the others.
    const ASKED_ABOUT: usize = 50;
}

impl Session {
    /// The ticked rows of the list on screen, `None` when there are none.
    pub fn selection(&self) -> Option<&Selection> {
        let state = self.area::<ListState>()?;
        let is_here = self.page == Page::Mail && state.of == self.mail.listed;
        (is_here && !state.selection.is_empty()).then_some(&state.selection)
    }

    /// The ticked messages that are still in the list, newest first.
    pub fn selected_messages(&self) -> Vec<MessageId> {
        let list = self.mail.rows.order().shown();
        self.selection()
            .map_or_else(Vec::new, |selection| selection.within(list))
    }

    pub(super) fn alike(&self) -> Option<&Alike> {
        let ticked = self.selection()?.len();
        let alike = self.area::<ListState>()?.alike.as_ref()?;
        (alike.ids.len() > ticked).then_some(alike)
    }

    /// An open mail stands over the list, and keys are about that mail.
    pub(super) fn is_list_covered(&self) -> bool {
        self.mail.is_reading && self.is_wide()
    }

    fn change_selection(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Selection)) {
        if self.page != Page::Mail || self.is_messenger() {
            return;
        }
        let listed = self.mail.listed.clone();
        let state = self.area_mut::<ListState>();
        if state.of != listed {
            state.of = listed;
            state.selection = Selection::default();
        }
        state.question = None;
        change(&mut state.selection);
        self.look_for_alike(cx);
        cx.notify();
    }

    pub fn toggle_selected(&mut self, id: MessageId, cx: &mut Context<Self>) {
        self.change_selection(cx, |selection| selection.toggle(id));
    }

    /// X ticks the row under the cursor.
    pub(super) fn toggle_current(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.current_message().filter(|_| !self.is_list_covered()) {
            self.toggle_selected(id, cx);
        }
    }

    pub(super) fn select_up_to(&mut self, id: MessageId, cx: &mut Context<Self>) {
        let list = self.mail.rows.order().shown().clone();
        let cursor = self.mail.cursor;
        self.mail.cursor = Some(id);
        self.change_selection(cx, |selection| selection.extend(&list, cursor, id));
    }

    /// Shift with an arrow takes the next row along.
    pub(super) fn select_step(&mut self, forward: bool, cx: &mut Context<Self>) {
        if self.page != Page::Mail || self.is_list_covered() {
            return;
        }
        let Some(from) = self.mail.cursor.filter(|id| self.position(*id).is_some()) else {
            return self.step(forward, cx);
        };
        let position = self.position(from).unwrap_or_default();
        let next = if forward {
            Some(position + 1)
        } else {
            position.checked_sub(1)
        };
        let list = self.mail.rows.order().shown().clone();
        // At the end the row itself is still taken.
        let to = next.and_then(|next| list.get(next)).copied();
        let to = to.unwrap_or(from);
        self.mail.cursor = Some(to);
        self.change_selection(cx, |selection| selection.step(&list, from, to));
    }

    /// Ctrl+A takes the whole view, also what was never on the screen.
    pub(super) fn select_all(&mut self, cx: &mut Context<Self>) {
        if self.is_list_covered() {
            return;
        }
        if !self.mail.rows.order().is_whole() {
            // It is a matter of a moment.
            return self.inform(t!("list.still_reading"), cx);
        }
        let ids = self.mail.rows.order().shown().clone();
        self.change_selection(cx, |selection| *selection = Selection::whole(ids));
    }

    pub(super) fn select_alike(&mut self, cx: &mut Context<Self>) {
        if let Some(ids) = self.alike().map(|alike| alike.ids.clone()) {
            self.change_selection(cx, |selection| *selection = Selection::whole(ids));
        }
    }

    /// Takes the ticks or the question away. False when there was nothing.
    pub fn clear_selection(&mut self, cx: &mut Context<Self>) -> bool {
        let had_question = self.question().is_some();
        let had_selection = self.selection().is_some();
        if had_question || had_selection {
            let state = self.area_mut::<ListState>();
            state.question = None;
            if !had_question {
                state.selection = Selection::default();
                state.alike = None;
            }
            cx.notify();
        }
        had_question || had_selection
    }

    pub(super) fn forget_selection(&mut self) {
        let moving = self.area_mut::<ListState>().moving.take();
        *self.area_mut() = ListState {
            moving,
            ..ListState::default()
        };
    }

    /// Whether so many ticked messages are more than the eye can check.
    pub(super) fn is_out_of_sight(&self, ids: &[MessageId]) -> bool {
        ids.len() > ListState::ASKED_ABOUT || self.beyond_view(ids) > 0
    }

    /// How many rows are ticked, and how many of them are not on the screen.
    /// Asked with every frame, so a long list is not gone through.
    pub(super) fn ticked_count(&self) -> Option<(usize, usize)> {
        const EXACT: usize = 2_000;
        let selection = self.selection()?;
        if selection.len() <= EXACT {
            let ids = self.selected_messages();
            return (!ids.is_empty()).then(|| (ids.len(), self.beyond_view(&ids)));
        }
        let shown = self.mail.view.clone();
        let shown = shown.filter_map(|row| self.mail.rows.id_at(row));
        let on_screen = shown.filter(|id| selection.has(*id)).count();
        Some((selection.len(), selection.len().saturating_sub(on_screen)))
    }

    /// How many of them do not stand on the screen.
    pub(super) fn beyond_view(&self, ids: &[MessageId]) -> usize {
        let view = &self.mail.view;
        let shown = view.clone().filter_map(|row| self.mail.rows.id_at(row));
        let on_screen = shown
            .filter(|id| ids.binary_search_by(|other| id.cmp(other)).is_ok())
            .count();
        ids.len() - on_screen
    }

    /// Counts what else the sender of the ticked mail sent to this list.
    fn look_for_alike(&mut self, cx: &mut Context<Self>) {
        let count = self.selection().map_or(0, Selection::len);
        if count > ListState::ASKED_ABOUT {
            return;
        }
        let ids = self.selected_messages();
        let rows = &self.mail.rows;
        let mut senders = ids.iter().map(|id| rows.message(*id));
        let first = senders.next().flatten().filter(|first| !first.outgoing);
        let is_one = first.is_some_and(|first| {
            senders.all(|other| other.is_some_and(|other| other.from.email == first.from.email))
        });
        let Some(sender) = first.filter(|_| is_one).map(|first| first.from.clone()) else {
            self.area_mut::<ListState>().alike = None;
            return;
        };
        let known = self.area::<ListState>().and_then(|it| it.alike.as_ref());
        if known.is_some_and(|known| known.address == sender.email) || self.list_key().is_search {
            return;
        }
        let filter = ListFilter {
            sender: Some(sender.email.clone()),
            ..self.list_filter()
        };
        let (store, scope) = (self.services.store.clone(), self.mail.scope.clone());
        let listed = self.mail.listed.clone();
        let reading = cx.background_spawn(async move { store.list_ids(&scope, &filter, None) });
        cx.spawn(async move |this, cx| {
            let found = reading.await;
            this.update(cx, |session, cx| {
                if session.mail.listed != listed {
                    return;
                }
                match found {
                    Ok(mut ids) => {
                        // Folded mail is not in the list and is not ticked.
                        let shown = session.mail.rows.order().shown();
                        ids.retain(|id| shown.binary_search_by(|other| id.cmp(other)).is_ok());
                        session.area_mut::<ListState>().alike = Some(Alike {
                            address: sender.email.clone(),
                            name: sender.display_name().to_owned(),
                            ids: ids.into(),
                        });
                        cx.notify();
                    }
                    Err(error) => session.report(error),
                }
            })
            .ok();
        })
        .detach();
    }

    /// Whether the list on screen holds what was thrown away.
    pub fn is_in_trash(&self) -> bool {
        self.listed_role() == Some(FolderRole::Trash)
    }

    pub fn lists_spam(&self) -> bool {
        self.lists_all_spam() || self.listed_role() == Some(FolderRole::Spam)
    }

    /// Whether the rows on screen are those of the opened folder. A search
    /// finds mail anywhere, and for a moment another list still stands there.
    pub(super) fn lists_scope(&self) -> bool {
        let is_here = |listed: &ListKey| !listed.is_search && *listed == self.list_key();
        self.mail.listed.as_ref().is_some_and(is_here)
    }

    pub fn lists_all_spam(&self) -> bool {
        matches!(self.mail.scope, MailScope::Spam { .. }) && self.lists_scope()
    }

    /// The role of the folder that all rows on screen are in. What a key does
    /// to them can depend on it.
    pub(super) fn listed_role(&self) -> Option<FolderRole> {
        self.scope_role().filter(|_| self.lists_scope())
    }

    /// The role of the folder that was opened, for what stands around the list.
    pub(super) fn scope_role(&self) -> Option<FolderRole> {
        match &self.mail.scope {
            MailScope::Role { role, .. } => Some(*role),
            MailScope::Folder(id) => {
                let mut folders = self.mail.folders.iter();
                let folder = folders.find(|folder| folder.id == *id);
                folder.map(|folder| folder.role)
            }
            _ => None,
        }
    }
}
