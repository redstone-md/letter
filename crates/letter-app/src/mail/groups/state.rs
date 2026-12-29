//! Which groups are known, and the one under the cursor.

use std::sync::Arc;

use chrono::{TimeDelta, Utc};
use gpui::{AppContext as _, Context};
use letter_attention::{Incidents as _, MessageKey, Party, Stream, Target};
use letter_mail::MessageId;
use rust_i18n::t;

use super::GROUPS;
use crate::{
    app::{
        groups::{GroupReader, Groups, Newsletter, NoticeGroup},
        triage::Fault,
    },
    session::{Page, Session},
    shared::errors::describe,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Tab {
    #[default]
    Notices,
    Newsletters,
}

/// A group, whatever mail joins it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum GroupId {
    State(Stream),
    /// One without a state goes by its oldest mail.
    Repeated(Party, Option<MessageKey>),
    Newsletter(Target),
}

/// `Session::area::<GroupsState>()`.
#[derive(Default)]
pub struct GroupsState {
    pub tab: Tab,
    pub groups: Option<Arc<Groups>>,
    /// Why they could not be read.
    pub fault: Option<String>,
    cursor: Option<GroupId>,
    is_reading: bool,
    is_stale: bool,
}

/// The group under the cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Group {
    Notices(NoticeGroup),
    Newsletter(Newsletter),
}

impl Group {
    pub fn newest(&self) -> MessageId {
        match self {
            Self::Notices(group) => group.newest,
            Self::Newsletter(group) => group.newest,
        }
    }

    /// The newest mail of each of its texts, the newest first.
    pub fn voices(&self) -> Vec<MessageId> {
        match self {
            Self::Notices(group) => {
                let mut voices = group.voices.clone();
                voices.sort_unstable_by(|one, other| other.cmp(one));
                voices
            }
            Self::Newsletter(group) => vec![group.newest],
        }
    }
}

impl GroupId {
    fn of(group: &NoticeGroup) -> Self {
        match &group.stream {
            Some(stream) => Self::State(stream.clone()),
            None => Self::Repeated(group.party.clone(), group.mails.last().cloned()),
        }
    }
}

impl GroupsState {
    /// What a page draws, without the borrow of the session.
    pub fn shown(&self) -> Self {
        Self {
            tab: self.tab,
            groups: self.groups.clone(),
            fault: self.fault.clone(),
            cursor: self.cursor.clone(),
            ..Self::default()
        }
    }

    pub fn count(&self, tab: Tab) -> usize {
        self.groups.as_ref().map_or(0, |groups| match tab {
            Tab::Notices => groups.notices.len(),
            Tab::Newsletters => groups.newsletters.len(),
        })
    }

    /// The first one until a key or the pointer chose another.
    pub fn position(&self) -> Option<usize> {
        let groups = self.groups.as_ref()?;
        let found = match (&self.cursor, self.tab) {
            (Some(id), Tab::Notices) => {
                let mut notices = groups.notices.iter();
                notices.position(|it| GroupId::of(it) == *id)
            }
            (Some(GroupId::Newsletter(target)), Tab::Newsletters) => groups
                .newsletters
                .iter()
                .position(|it| it.target == *target),
            _ => None,
        };
        found.or_else(|| (self.count(self.tab) > 0).then_some(0))
    }

    pub fn current(&self) -> Option<Group> {
        let groups = self.groups.as_ref()?;
        let at = self.position()?;
        match self.tab {
            Tab::Notices => groups.notices.get(at).cloned().map(Group::Notices),
            Tab::Newsletters => groups.newsletters.get(at).cloned().map(Group::Newsletter),
        }
    }

    fn put_at(&mut self, index: usize) {
        let Some(groups) = &self.groups else { return };
        let id = match self.tab {
            Tab::Notices => groups.notices.get(index).map(GroupId::of),
            Tab::Newsletters => {
                let group = groups.newsletters.get(index);
                group.map(|group| GroupId::Newsletter(group.target.clone()))
            }
        };
        self.cursor = id.or(self.cursor.take());
    }
}

impl Session {
    pub fn groups_state(&mut self) -> &mut GroupsState {
        self.area_mut::<GroupsState>()
    }

    /// Opens the page, with what was shown there last if no tab is named.
    pub fn show_groups(&mut self, tab: Option<Tab>, cx: &mut Context<Self>) {
        let state = self.groups_state();
        state.tab = tab.unwrap_or(state.tab);
        let is_known = state.groups.is_some() && !state.is_stale;
        self.go_to(Page::Area(GROUPS), cx);
        if !is_known {
            self.read_groups(cx);
        }
    }

    pub fn choose_group(&mut self, index: usize, cx: &mut Context<Self>) {
        self.groups_state().put_at(index);
        cx.notify();
    }

    pub fn step_group(&mut self, forward: bool, cx: &mut Context<Self>) {
        let state = self.groups_state();
        let last = state.count(state.tab).saturating_sub(1);
        let at = state.position().unwrap_or_default();
        let next = if forward {
            (at + 1).min(last)
        } else {
            at.saturating_sub(1)
        };
        self.choose_group(next, cx);
    }

    /// Something changed in the stores. They are read again when they are
    /// looked at, one reading at a time.
    pub fn renew_groups(&mut self, cx: &mut Context<Self>) {
        let is_shown = self.ground == Page::Area(GROUPS);
        let state = self.groups_state();
        state.is_stale = true;
        if is_shown && !state.is_reading {
            self.read_groups(cx);
        }
    }

    pub fn group_reader(&self) -> GroupReader {
        let services = &self.services;
        GroupReader::new(
            services.store.clone(),
            services.work.clone(),
            services.desk.clone(),
        )
    }

    /// Reads the groups in the same step as a decision, so that the page shows
    /// it in the frame of the bar that names it. `None` on other pages.
    pub fn groups_after(&self) -> impl FnOnce() -> Option<Groups> + Send + use<> {
        let is_shown = self.ground == Page::Area(GROUPS);
        let reader = is_shown.then(|| self.group_reader());
        move || {
            let read = reader?.read(Utc::now());
            // The page is read once more, and then says what is wrong.
            read.inspect_err(|error| tracing::warn!(%error, "the groups cannot be read"))
                .ok()
        }
    }

    pub fn show_groups_after(&mut self, groups: Option<Groups>) {
        if let Some(groups) = groups {
            self.groups_state().groups = Some(Arc::new(groups));
        }
    }

    pub fn read_groups(&mut self, cx: &mut Context<Self>) {
        let state = self.groups_state();
        (state.is_reading, state.is_stale) = (true, false);
        let reader = self.group_reader();
        let reading = cx.background_spawn(async move { reader.read(Utc::now()) });
        cx.spawn(async move |this, cx| {
            let read = reading.await;
            this.update(cx, |session, cx| session.show_read_groups(read, cx))
                .ok();
        })
        .detach();
    }

    fn show_read_groups(&mut self, read: Result<Groups, Fault>, cx: &mut Context<Self>) {
        let state = self.groups_state();
        state.is_reading = false;
        match read {
            Ok(groups) => {
                state.fault = None;
                state.groups = Some(Arc::new(groups));
            }
            Err(error) => {
                tracing::warn!(%error, "the groups cannot be read");
                state.fault = Some(describe(&error.into()));
            }
        }
        let is_stale = state.is_stale;
        cx.notify();
        if is_stale {
            self.renew_groups(cx);
        }
    }

    /// "Tell me if it is open longer than"; `None` is the usual limit.
    pub fn limit_group(
        &mut self,
        group: &NoticeGroup,
        limit: Option<TimeDelta>,
        cx: &mut Context<Self>,
    ) {
        let Some(stream) = group.stream.clone() else {
            return;
        };
        let before = group.limit;
        self.set_limit(stream.clone(), limit, cx, move |session, cx| {
            session.keep_way_back(move |session, cx| {
                session.set_limit(stream, before, cx, |session, cx| {
                    session.inform(t!("groups.bar.limit_back"), cx);
                });
                true
            });
            session.confirm(t!("groups.bar.limit"), cx);
        });
    }

    fn set_limit(
        &self,
        stream: Stream,
        limit: Option<TimeDelta>,
        cx: &mut Context<Self>,
        finish: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) {
        let work = self.services.work.clone();
        let write = move |_: &_| Ok(work.set_limit(&stream, limit)?);
        self.write_down(write, cx, |session, done, cx| {
            if done.is_some() {
                finish(session, cx);
                session.renew_groups(cx);
            }
        });
    }
}
