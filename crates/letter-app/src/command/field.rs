//! The command field: what is typed in it, and what Enter does.

use std::{
    collections::HashMap,
    ops::Range,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use gpui::{
    AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, ScrollHandle, Task, Window,
};
use letter_mail::{Chip, QueryError, QueryErrorKind, SearchQuery};
use rust_i18n::t;

use super::{
    chips::parse,
    commands::{Command, all},
    finder::{Found, Search},
    rows::{Item, Row, Target, of_commands, of_query, proposed},
};
use crate::{
    session::Session,
    shared::{
        errors::describe,
        ui::{SmoothScroll, TextField, TextFieldEvent},
    },
};

/// Typing goes on faster than this, so only its end is searched.
const PAUSE: Duration = Duration::from_millis(70);
/// Before it only commands are looked for.
pub const COMMANDS_ONLY: char = '>';

/// The field is done.
pub enum Finished {
    /// Nothing was chosen.
    Left,
    /// Something else is on the screen now.
    Went,
    Run(&'static Command),
}

pub struct CommandField {
    pub(super) session: Entity<Session>,
    /// Of the whole sheet.
    pub focus: FocusHandle,
    pub(super) field: Entity<TextField>,
    /// The key of each command, where the keyboard was before.
    pub(super) keys: HashMap<&'static str, String>,
    pub(super) rows: Vec<Row>,
    /// What the user chose with the arrows.
    pub(super) selected: Option<Target>,
    /// Something is typed besides the sign for commands.
    is_filled: bool,
    pub(super) query: SearchQuery,
    pub(super) chips: Vec<(Range<usize>, Chip)>,
    pub(super) errors: Vec<QueryError>,
    pub(super) found: Option<Found>,
    pub(super) fault: Option<String>,
    /// The answer to what is typed did not come yet.
    pub(super) is_searching: bool,
    /// Enter was pressed before the answer came.
    pub(super) is_awaited: bool,
    newest: Arc<AtomicUsize>,
    searching: Option<Task<()>>,
    pub(super) scroll: ScrollHandle,
    pub(super) smooth: SmoothScroll,
}

impl EventEmitter<Finished> for CommandField {}

impl Focusable for CommandField {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl CommandField {
    /// `places` are where keys are looked up, the first that knows one wins.
    pub fn new(
        session: Entity<Session>,
        text: &str,
        places: &[FocusHandle],
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = cx.new(|cx| {
            TextField::new(t!("command.hint"), cx)
                .frameless()
                .with_text(text)
        });
        cx.subscribe(&field, |this, _, event, cx| {
            if *event == TextFieldEvent::Changed {
                this.follow_text(PAUSE, cx);
            }
        })
        .detach();
        cx.observe(&session, |this, _, cx| this.build_rows(cx))
            .detach();
        let keys = all().filter_map(|command| {
            let key = places
                .iter()
                .find_map(|place| command.key_in(place, window));
            Some((command.name, key?))
        });
        let scroll = ScrollHandle::new();
        let mut this = Self {
            session,
            focus: cx.focus_handle(),
            field,
            keys: keys.collect(),
            rows: Vec::new(),
            selected: None,
            is_filled: false,
            query: SearchQuery::default(),
            chips: Vec::new(),
            errors: Vec::new(),
            found: None,
            fault: None,
            is_searching: false,
            is_awaited: false,
            newest: Arc::default(),
            searching: None,
            smooth: SmoothScroll::new(&scroll),
            scroll,
        };
        this.follow_text(Duration::ZERO, cx);
        this
    }

    pub(super) fn text(&self, cx: &gpui::App) -> String {
        self.field.read(cx).text().to_owned()
    }

    /// Another text, for a chip that was clicked. The keyboard stays.
    pub(super) fn set_text(&self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.set_text(text, cx));
        window.focus(&self.field.focus_handle(cx), cx);
    }

    /// An error in what is still being typed is no error yet.
    pub(super) fn is_unfinished(&self, error: &QueryError, cx: &gpui::App) -> bool {
        let is_last = error.at.end == self.field.read(cx).text().len();
        is_last && error.kind != QueryErrorKind::UnknownField
    }

    fn follow_text(&mut self, pause: Duration, cx: &mut Context<Self>) {
        let text = self.text(cx);
        self.selected = None;
        let typed = text.strip_prefix(COMMANDS_ONLY).unwrap_or(&text);
        self.is_filled = !typed.trim().is_empty();
        self.is_awaited = false;
        self.fault = None;
        self.scroll.scroll_to_item(0);
        if text.starts_with(COMMANDS_ONLY) {
            (self.query, self.errors) = Default::default();
            self.chips.clear();
        } else {
            let session = self.session.read(cx);
            (self.query, self.errors) = parse(&text, session);
            self.chips = SearchQuery::chips_in(&text, &session.accounts);
        }
        let has_error = self
            .errors
            .iter()
            .any(|error| !self.is_unfinished(error, cx));
        let is_empty = self.query.words.is_empty() && self.query.chips.is_empty();
        let number = self.newest.fetch_add(1, Ordering::Relaxed) + 1;
        if is_empty || has_error {
            self.found = None;
            self.is_searching = false;
            self.searching = None;
        } else {
            self.search(number, pause, cx);
        }
        self.build_rows(cx);
    }

    fn search(&mut self, number: usize, pause: Duration, cx: &mut Context<Self>) {
        self.is_searching = true;
        let session = self.session.read(cx);
        let services = session.services.clone();
        let search = Search {
            query: self.query.clone(),
            account: session.account_with(&session.sender_for(None)),
            number,
            newest: self.newest.clone(),
        };
        // A newer text drops this task and with it the older answer.
        self.searching = Some(cx.spawn(async move |this, cx| {
            if !pause.is_zero() {
                cx.background_executor().timer(pause).await;
            }
            let work = cx.background_spawn(async move { search.run(&services) });
            let answer = work.await;
            this.update(cx, |this, cx| this.take_answer(answer, cx))
                .ok();
        }));
    }

    fn take_answer(&mut self, answer: anyhow::Result<Option<Found>>, cx: &mut Context<Self>) {
        self.is_searching = false;
        match answer {
            Ok(Some(found)) => self.found = Some(found),
            Ok(None) => return,
            Err(error) => {
                tracing::warn!(%error, "a search failed");
                self.found = None;
                self.fault = Some(describe(&error));
            }
        }
        self.build_rows(cx);
        // Nobody has seen yet that Enter would carry out a command: whoever
        // looks for "archive" and finds nothing archives nothing.
        let is_command = |item: &Item| matches!(item.target, Target::Run(_));
        let is_unseen = self.current().is_some_and(|(_, item)| is_command(item));
        if std::mem::take(&mut self.is_awaited) && !is_unseen {
            self.choose(false, cx);
        }
    }

    fn build_rows(&mut self, cx: &mut Context<Self>) {
        let text = self.text(cx);
        let session = self.session.read(cx);
        self.rows = if let Some(typed) = text.strip_prefix(COMMANDS_ONLY) {
            of_commands(typed, session)
        } else if text.trim().is_empty() {
            proposed(session)
        } else {
            // A command has no sender and no date.
            let has_chips = !self.query.chips.is_empty() || !self.errors.is_empty();
            let words = if has_chips {
                String::new()
            } else {
                self.query.words.join(" ")
            };
            let mut rows = of_query(self.found.as_ref(), &words, session);
            if !self.errors.is_empty() {
                // The list would leave out the limit that is not understood.
                rows.retain(
                    |row| !matches!(row, Row::Item(it) if matches!(it.target, Target::AllMail)),
                );
            }
            rows
        };
        cx.notify();
    }

    fn items(&self) -> impl Iterator<Item = (usize, &Item)> {
        let rows = self.rows.iter().enumerate();
        rows.filter_map(|(index, row)| match row {
            Row::Item(item) => Some((index, item)),
            Row::Head(_) => None,
        })
    }

    /// The line that Enter means, and its place among the rows. It is the first
    /// one of an answer. Of an empty field it is none, or Enter would decide
    /// about a mail that nobody spoke of.
    pub(super) fn current(&self) -> Option<(usize, &Item)> {
        let chosen = self.selected.as_ref();
        let chosen =
            chosen.and_then(|target| self.items().find(|(_, item)| item.target.is(target)));
        chosen.or_else(|| self.items().next().filter(|_| self.is_filled))
    }

    pub(super) fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let current = self.current().map(|(index, _)| index);
        let next = match current {
            None => self.items().next().filter(|_| forward),
            Some(current) if forward => self.items().find(|(index, _)| *index > current),
            Some(current) => self.items().filter(|(index, _)| *index < current).last(),
        };
        let Some((index, item)) = next else {
            return;
        };
        let target = item.target.clone();
        // The name of its group comes into view with the first line.
        let is_first = matches!(self.rows.get(index.wrapping_sub(1)), Some(Row::Head(_)));
        if is_first {
            self.scroll.scroll_to_item(index - 1);
        }
        self.scroll.scroll_to_item(index);
        self.selected = Some(target);
        cx.notify();
    }
}
