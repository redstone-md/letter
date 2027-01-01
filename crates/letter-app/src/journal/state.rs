//! What of the journal is open, and what can be done there.

use std::{cell::OnceCell, sync::Arc};

use chrono::{Local, Utc};
use gpui::{AppContext, Context};
use letter_accounts::AccountId;
use rust_i18n::t;

use super::{
    JOURNAL,
    entry::{By, Entry, Fate, Inside, Journal, Line, Name, Period, WayBack},
    insides::{self, Rows},
    reader::{Extent, JournalReader},
};
use crate::{
    session::{Page, Session},
    shared::plural::plural,
};

/// The journal is read again when one of these changed. Mail that comes is
/// none of them: its entries would push the others down while they are read.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Moment {
    revision: usize,
    acts: usize,
    decided: usize,
    visits: u64,
    language: String,
}

/// `Session::area::<JournalState>()`.
#[derive(Default)]
pub struct JournalState {
    pub period: Period,
    pub by: Option<By>,
    pub account: Option<AccountId>,
    /// The last one that was read; also while another one is read.
    pub journal: Option<Arc<Journal>>,
    pub has_failed: bool,
    pub cursor: Option<Name>,
    pub opened: Option<Name>,
    inside: Option<Arc<Rows>>,
    /// Counts what changes the journal without being an act.
    revision: usize,
    read_at: Option<Moment>,
    /// Tells the answer that is waited for from older ones.
    reading: usize,
    /// Servers answer faster than a year can be read. What they changed
    /// meanwhile is read when this one is on the screen.
    pub is_reading: bool,
}

impl JournalState {
    /// What the page shows, from top to bottom.
    pub fn lines(&self) -> Vec<Line> {
        let Some(journal) = &self.journal else {
            return Vec::new();
        };
        let mut lines = Vec::new();
        for by in By::ALL {
            if self.by.is_some_and(|only| only != by) {
                continue;
            }
            let entries = journal.entries.iter().enumerate();
            let entries: Vec<_> = entries.filter(|(_, entry)| entry.by == by).collect();
            if entries.is_empty() {
                continue;
            }
            let count = match by {
                By::You => plural("journal.acts", entries.len() as u64),
                By::Letter | By::Programs => {
                    let mails = entries.iter().map(|(_, entry)| entry.mails).sum();
                    plural("list.of_mail", mails)
                }
            };
            lines.push(Line::Section(by, count));
            for (index, entry) in entries {
                lines.push(Line::Entry(index));
                if self.opened.as_ref() == Some(&entry.name) {
                    lines.extend(self.lines_inside(index));
                }
            }
        }
        if journal.is_cut {
            lines.push(Line::Note(t!("journal.cut").into_owned()));
        }
        lines
    }

    fn lines_inside(&self, index: usize) -> Vec<Line> {
        let Some(inside) = &self.inside else {
            return vec![Line::Note(t!("journal.reading").into_owned())];
        };
        let (rows, hidden) = inside.as_ref();
        let mut lines: Vec<_> = (0..rows.len())
            .map(|row| Line::Inside(index, row))
            .collect();
        if *hidden > 0 {
            lines.push(Line::Note(plural("bulk.more_mails", *hidden)));
        }
        lines
    }

    pub fn row(&self, index: usize) -> Option<&super::entry::Row> {
        self.inside.as_ref()?.0.get(index)
    }

    fn entry(&self, name: &Name) -> Option<&Entry> {
        let entries = &self.journal.as_ref()?.entries;
        entries.iter().find(|entry| entry.name == *name)
    }
}

impl Session {
    pub fn journal(&self) -> Option<&JournalState> {
        self.area::<JournalState>()
    }

    fn journal_moment(&self) -> Moment {
        let state = self.journal();
        Moment {
            revision: state.map_or(0, |state| state.revision),
            acts: self.actions_so_far(),
            decided: self.attention.decided,
            visits: self.visits,
            language: rust_i18n::locale().to_string(),
        }
    }

    /// Something in the logs changed that no key of the user did.
    pub fn note_in_journal(&mut self, cx: &mut Context<Self>) {
        self.area_mut::<JournalState>().revision += 1;
        cx.notify();
    }

    /// Reads the journal while it is on the screen, if it is out of date.
    pub(super) fn follow_journal(&mut self, cx: &mut Context<Self>) {
        let is_followed = self.journal().is_some_and(|state| {
            state.is_reading || state.read_at.as_ref() == Some(&self.journal_moment())
        });
        if self.page == Page::Area(JOURNAL) && !is_followed {
            self.read_journal(cx);
        }
    }

    pub(super) fn read_journal(&mut self, cx: &mut Context<Self>) {
        let moment = self.journal_moment();
        let reader = JournalReader {
            store: self.services.store.clone(),
            work: self.services.work.clone(),
            folders: self.mail.folders.clone(),
            now: Utc::now(),
            newsletters: OnceCell::default(),
        };
        let state = self.area_mut::<JournalState>();
        state.reading += 1;
        state.is_reading = true;
        let extent = Extent {
            period: state.period,
            today: Local::now().date_naive(),
            account: state.account.clone(),
        };
        state.read_at = Some(moment);
        let number = state.reading;
        let reading = cx.background_spawn(async move { reader.read(&extent) });
        cx.spawn(async move |this, cx| {
            let journal = reading.await;
            this.update(cx, |session, cx| {
                let state = session.area_mut::<JournalState>();
                if state.reading != number {
                    return;
                }
                state.is_reading = false;
                state.has_failed = journal.is_err();
                match journal {
                    Ok(journal) => state.journal = Some(Arc::new(journal)),
                    Err(error) => tracing::warn!(%error, "the journal was not read"),
                }
                session.read_inside(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Reads the mails of the open entry.
    fn read_inside(&mut self, cx: &mut Context<Self>) {
        let (store, work) = (self.services.store.clone(), self.services.work.clone());
        let state = self.area_mut::<JournalState>();
        let entry = state.opened.as_ref().and_then(|name| state.entry(name));
        let Some(entry) = entry else {
            state.opened = None;
            state.inside = None;
            return;
        };
        let (name, inside) = (entry.name.clone(), entry.inside.clone());
        let reading = cx.background_spawn(async move { insides::read(&store, &work, &inside) });
        cx.spawn(async move |this, cx| {
            let rows = reading.await;
            this.update(cx, |session, cx| {
                match rows {
                    Ok(rows) => {
                        let state = session.area_mut::<JournalState>();
                        if state.opened.as_ref() == Some(&name) {
                            state.inside = Some(Arc::new(rows));
                        }
                    }
                    Err(error) => session.report(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Changes what is asked for, and reads it.
    pub(super) fn ask_journal(
        &mut self,
        change: impl FnOnce(&mut JournalState),
        cx: &mut Context<Self>,
    ) {
        change(self.area_mut::<JournalState>());
        self.read_journal(cx);
        cx.notify();
    }

    pub(super) fn step_journal(&mut self, forward: bool, cx: &mut Context<Self>) {
        let state = self.area_mut::<JournalState>();
        let Some(journal) = state.journal.clone() else {
            return;
        };
        let lines = state.lines().into_iter().filter_map(|line| match line {
            Line::Entry(index) => Some(&journal.entries[index].name),
            _ => None,
        });
        let names: Vec<_> = lines.collect();
        let current = state.cursor.as_ref();
        let current = names.iter().position(|name| Some(*name) == current);
        let last = names.len().saturating_sub(1);
        let next = match current {
            None => 0,
            Some(index) if forward => (index + 1).min(last),
            Some(index) => index.saturating_sub(1),
        };
        state.cursor = names.get(next).map(|name| (*name).clone());
        cx.notify();
    }

    pub(super) fn open_journal_entry(&mut self, cx: &mut Context<Self>) {
        let name = self.journal().and_then(|state| state.cursor.clone());
        if let Some(name) = name {
            self.toggle_journal_entry(&name, cx);
        }
    }

    /// Shows the mails of an entry below it, or hides them.
    pub(super) fn toggle_journal_entry(&mut self, name: &Name, cx: &mut Context<Self>) {
        let state = self.area_mut::<JournalState>();
        state.cursor = Some(name.clone());
        state.inside = None;
        let entry = state.entry(name);
        let has_mails = entry.is_some_and(|entry| entry.inside != Inside::Nothing);
        let is_open = state.opened.as_ref() == Some(name);
        state.opened = (has_mails && !is_open).then(|| name.clone());
        self.read_inside(cx);
        cx.notify();
    }

    pub(super) fn take_back_entry(&mut self, name: &Name, cx: &mut Context<Self>) {
        let entry = self.journal().and_then(|state| state.entry(name));
        let Some(Fate::Open(way_back, _)) = entry.map(|entry| entry.fate.clone()) else {
            return;
        };
        match way_back {
            WayBack::Job(job) => self.take_back_jobs(vec![job], cx),
            WayBack::Deletion(job) => self.stop_deletion(job, cx),
            WayBack::Decisions(decisions) => {
                self.undo_decisions(decisions, t!("bar.undone.decision").into_owned(), cx);
            }
        }
    }
}
