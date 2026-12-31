//! The tour through the window with invented mail: which stop it is at, and
//! what has to happen for the next one. The user does every thing himself, by
//! mouse, key or command, so only what became of it counts here.

use std::process::{Command, Stdio};

use gpui::{AppContext as _, Context};
use letter_attention::{CaseId, MessageKey, ReturnItem};
use letter_language::Language;
use rust_i18n::t;

use super::{Page, Session, attention_state::UnclearRow};
use crate::{app::presence::autostart::program, shared::keys::shortcut};

/// Whose mail Letter does not understand.
const STRANGER: &str = "orders@harbourprint.example";
/// So many letters of a name make a search.
const TYPED: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TourStop {
    /// Open the first case.
    Row,
    /// Close it.
    Done,
    /// Take that back.
    Undo,
    /// Make a case of an unclear mail.
    Unclear,
    /// Find somebody.
    Search,
    End,
}

impl TourStop {
    pub const COUNT: usize = 5;

    pub fn number(self) -> usize {
        self as usize + 1
    }
}

/// `Session::tour`.
#[derive(Debug, Default)]
pub struct TourState {
    pub stop: Option<TourStop>,
    /// The case that is closed and brought back.
    case: Option<CaseId>,
    mail: Option<MessageKey>,
}

impl Session {
    /// Whether this is the example with invented mail.
    pub fn is_example(&self) -> bool {
        !self.services.is_online
    }

    /// The tour in a window of its own, so that nothing real can be touched and
    /// the mail goes on being read. Inside of the example it begins at once.
    pub fn start_example(&mut self, cx: &mut Context<Self>) {
        if self.is_example() {
            return self.begin_tour(cx);
        }
        self.inform(t!("welcome.tour.opening"), cx);
        let language = Language::from_tag(&rust_i18n::locale());
        let theme = self.settings.appearance.theme.clone();
        let running = cx.background_spawn(async move {
            let mut example = Command::new(program()?);
            example.args(["--demo", "--tour", "--theme", &theme]);
            if let Some(language) = language {
                example.args(["--language", language.tag()]);
            }
            example.stdin(Stdio::null()).status()
        });
        cx.spawn(async move |this, cx| {
            let ended = running.await;
            this.update(cx, |session, cx| match ended {
                Ok(status) if status.success() => session.note_tour(cx),
                failed => {
                    tracing::error!(?failed, "the example does not start");
                    let words = t!("welcome.tour.failed", keys = shortcut("K"));
                    session.tell(words, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    pub fn begin_tour(&mut self, cx: &mut Context<Self>) {
        self.welcome.layer = None;
        self.tour = TourState {
            stop: Some(TourStop::Row),
            ..TourState::default()
        };
        self.show_first_case(cx);
    }

    /// Enter opens the case that has the cursor.
    fn show_first_case(&mut self, cx: &mut Context<Self>) {
        self.go_to(Page::Now, cx);
        if let Some(first) = self.attention.board.needs_me.first() {
            self.focus_item(ReturnItem::Case(first.id), cx);
        }
    }

    pub fn end_tour(&mut self, cx: &mut Context<Self>) {
        self.tour = TourState::default();
        cx.notify();
    }

    /// Goes back to where the stop is, after a walk elsewhere.
    pub fn return_to_tour(&mut self, cx: &mut Context<Self>) {
        match self.tour.stop {
            Some(TourStop::Done) => match self.tour.case {
                Some(case) => self.open_item(ReturnItem::Case(case), cx),
                None => self.go_to(Page::Now, cx),
            },
            Some(TourStop::Unclear) => self.show_unclear_mail(cx),
            Some(TourStop::Row) => self.show_first_case(cx),
            _ => self.go_to(Page::Now, cx),
        }
    }

    /// Whether the thing of the stop is on another page. In a narrow window it
    /// may be out of sight and yet here.
    pub fn is_off_tour(&self) -> bool {
        let is_reading = self.mail.is_reading;
        match self.tour.stop {
            Some(TourStop::Row) => self.page != Page::Now || is_reading,
            Some(TourStop::Done) => {
                let case = self.tour.case.map(ReturnItem::Case);
                !is_reading || self.current_item() != case
            }
            Some(TourStop::Unclear) => self.ground != Page::Unclear,
            _ => false,
        }
    }

    /// Goes on when the thing of this stop has happened.
    pub fn follow_tour(&mut self, cx: &mut Context<Self>) {
        let attention = &self.attention;
        let is_open = |case: CaseId| attention.board.needs_me.iter().any(|it| it.id == case);
        let next = match self.tour.stop {
            Some(TourStop::Row) if self.mail.is_reading => match self.current_item() {
                Some(ReturnItem::Case(case)) => {
                    self.tour.case = Some(case);
                    TourStop::Done
                }
                _ => return,
            },
            // The board was judged anew, and the cursor stood on what it was.
            Some(TourStop::Row) if self.page == Page::Now && attention.cursor.is_none() => {
                if !attention.board.needs_me.is_empty() {
                    self.show_first_case(cx);
                }
                return;
            }
            Some(TourStop::Done) if self.tour.case.is_some_and(|it| !is_open(it)) => {
                self.go_to(Page::Now, cx);
                TourStop::Undo
            }
            Some(TourStop::Undo) if self.tour.case.is_some_and(is_open) => {
                self.show_unclear_mail(cx);
                if self.tour.mail.is_none() {
                    TourStop::Search
                } else {
                    TourStop::Unclear
                }
            }
            Some(TourStop::Unclear) => {
                let mail = self.tour.mail.as_ref();
                if mail.is_none_or(|it| self.attention.case_of(it).is_none()) {
                    return;
                }
                self.go_to(Page::Now, cx);
                TourStop::Search
            }
            _ => return,
        };
        self.tour.stop = Some(next);
        cx.notify();
    }

    /// The command field found something for these words.
    pub fn note_find(&mut self, words: &str, cx: &mut Context<Self>) {
        let is_name = words.trim().chars().count() >= TYPED;
        if self.tour.stop == Some(TourStop::Search) && is_name {
            self.tour.stop = Some(TourStop::End);
            cx.notify();
        }
    }

    /// Opens the mail that waits for a decision of the user.
    fn show_unclear_mail(&mut self, cx: &mut Context<Self>) {
        self.go_to(Page::Unclear, cx);
        let unclear = &self.attention.board.unclear;
        let mut rows = unclear.entries.iter().flat_map(|entry| &entry.rows);
        let is_meant = |row: &&UnclearRow| row.address == STRANGER;
        self.tour.mail = rows.find(is_meant).map(|row| row.key.clone());
        if let Some(mail) = self.tour.mail.clone() {
            self.focus_item(ReturnItem::Mail(mail), cx);
        }
    }
}
