//! The shelf below Now, joined with the mail it shows: which sheet the pointer
//! is on, which place is asked for, and what a click opens.

mod legend;
mod tip;

use std::{cell::RefCell, rc::Rc, sync::Arc};

use gpui::{
    AnyElement, App, ClickEvent, Context, CursorStyle, Entity, FocusHandle, MouseMoveEvent, Pixels,
    StyleRefinement, Task, Window, div, prelude::*, px,
};
use letter_attention::ReturnItem;
use letter_core::Place;
use letter_mail::{Arrival, MessageId};

use self::tip::Tip;
use crate::{
    session::{Page, Session, attention_state::Board},
    shared::{
        figures::{Level, Shelf, ShelfMark, ShelfMotion, ShelfPlace, shelf_drawing},
        ui::dp,
    },
};

/// The band below the sheet: the drawing, the line of numbers, air.
const OPEN: f32 = 148.;
const DRAWING: f32 = 104.;
const LEGEND: f32 = 34.;
/// A lower window keeps its room for the cases, in pixels.
const ROOMY: Pixels = px(600.);

pub struct DayShelf {
    session: Entity<Session>,
    board: Arc<Board>,
    mails: Rc<[Arrival]>,
    motion: Rc<RefCell<ShelfMotion>>,
    place: Rc<RefCell<ShelfPlace>>,
    /// The row of Now under the pointer.
    row: Option<ReturnItem>,
    /// The sheet under the pointer.
    mark: Option<ShelfMark>,
    tip: Option<Tip>,
    /// The place under the pointer, and the one that was clicked.
    previewed: Option<Place>,
    pinned: Option<Place>,
    reading: Option<Task<()>>,
    focus: FocusHandle,
}

impl DayShelf {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |this, _, cx| this.follow_session(cx))
            .detach();
        let board = session.read(cx).attention.board.clone();
        Self {
            session,
            mails: board.day.mails.clone().into(),
            board,
            motion: Rc::default(),
            place: Rc::default(),
            row: None,
            mark: None,
            tip: None,
            previewed: None,
            pinned: None,
            reading: None,
            focus: cx.focus_handle(),
        }
    }

    /// The shelf below the sheet, on Now only. A view that repaints alone.
    pub fn below_sheet(this: &Entity<Self>, window: &Window, cx: &App) -> Option<AnyElement> {
        let shelf = this.read(cx);
        let session = shelf.session.read(cx);
        let is_there = session.shows_attention()
            && session.ground == Page::Now
            && !session.mail.is_reading
            && session.attention.is_read
            && !session.accounts.is_empty();
        let height = if shelf.is_folded(window, cx) {
            LEGEND
        } else {
            OPEN
        };
        is_there.then(|| {
            let style = StyleRefinement::default()
                .w_full()
                .h(dp(height))
                .flex_none();
            this.clone().cached(style).into_any_element()
        })
    }

    fn is_folded(&self, window: &Window, cx: &App) -> bool {
        self.session.read(cx).settings.appearance.folded_shelf || !has_room(window)
    }

    fn follow_session(&mut self, cx: &mut Context<Self>) {
        let state = &self.session.read(cx).attention;
        let (board, row) = (state.board.clone(), state.hovered.clone());
        if !Arc::ptr_eq(&board, &self.board) {
            if *self.mails != *board.day.mails {
                let mails: Rc<[_]> = board.day.mails.clone().into();
                self.motion.borrow_mut().follow(&self.mails, &mails);
                self.mails = mails;
                self.mark = None;
            }
            self.board = board;
        }
        if row != self.row {
            self.row = row;
            self.lift();
        }
        // Language, folding and the state of the mailboxes stand here, too.
        cx.notify();
    }

    /// Lifts the sheet under the pointer, or the mails of the row under it.
    fn lift(&self) {
        let mails = match (&self.mark, &self.row) {
            (Some(mark), _) => vec![self.mail_of(mark).id],
            (None, Some(item)) => mails_of(&self.board, item),
            (None, None) => Vec::new(),
        };
        self.motion.borrow_mut().lift(&mails);
    }

    /// The mail that a sheet opens. A shared one opens the first that stands
    /// in the place it shows.
    fn mail_of(&self, mark: &ShelfMark) -> Arrival {
        let mails = &self.mails[mark.mails.clone()];
        let shown = mails.iter().find(|mail| mail.place == mark.place);
        *shown.unwrap_or(&mails[0])
    }

    fn point_at(&mut self, mark: Option<ShelfMark>, cx: &mut Context<Self>) {
        if mark == self.mark {
            return;
        }
        self.mark = mark;
        self.lift();
        self.read_tip(cx);
        cx.notify();
    }

    fn ask(&mut self, cx: &mut Context<Self>) {
        let term = self.previewed.or(self.pinned);
        self.motion.borrow_mut().ask(term);
        cx.notify();
    }

    fn open(&self, mark: &ShelfMark, cx: &mut Context<Self>) {
        let mail = self.mail_of(mark);
        let is_shared = mark.mails.len() > 1;
        self.session.update(cx, |session, cx| {
            let entries = session.attention.board.unclear.entries.iter();
            let row = entries
                .flat_map(|entry| &entry.rows)
                .find(|row| row.id == mail.id);
            match row.map(|row| ReturnItem::Mail(row.key.clone())) {
                Some(item) => session.open_item(item, cx),
                None if is_shared => session.open_place(mail.place, cx),
                None => session.open_message(mail.id, cx),
            }
        });
    }

    fn drawing(&self, level: Level, cx: &Context<Self>) -> impl IntoElement + use<> {
        let shelf = Shelf {
            mails: self.mails.clone(),
            since: self.board.day.since,
            motion: self.motion.clone(),
            place: self.place.clone(),
            level,
        };
        div()
            .id("sheets")
            .relative()
            .w_full()
            .h(dp(DRAWING))
            .flex_none()
            .role(gpui::Role::Image)
            .aria_label(self.sentence())
            .when(self.mark.is_some(), |this| {
                this.cursor(CursorStyle::PointingHand)
            })
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                let place = this.place.borrow();
                let mark = place.hit(event.position);
                let mark = mark.and_then(|mark| place.plan.marks.get(mark)).cloned();
                drop(place);
                this.point_at(mark, cx);
            }))
            .on_hover(cx.listener(|this, is_over: &bool, _, cx| {
                if !is_over {
                    this.point_at(None, cx);
                }
            }))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                if let Some(mark) = this.mark.take() {
                    this.lift();
                    this.open(&mark, cx);
                }
            }))
            .child(shelf_drawing(shelf))
            .children(self.tip_line(cx))
    }
}

fn has_room(window: &Window) -> bool {
    window.viewport_size().height >= ROOMY
}

/// Where a mail of the day stands that a row of Now shows.
fn mails_of(board: &Board, item: &ReturnItem) -> Vec<MessageId> {
    match item {
        ReturnItem::Case(id) => {
            let case = board.needs_me.iter().find(|case| case.id == *id);
            case.map_or_else(Vec::new, |case| case.messages.clone())
        }
        ReturnItem::Mail(key) => {
            let entries = board.unclear.entries.iter();
            let mut entries = entries.filter(|entry| entry.rows.iter().any(|row| row.key == *key));
            entries.next().map_or_else(Vec::new, |entry| {
                entry.rows.iter().map(|row| row.id).collect()
            })
        }
    }
}

impl Render for DayShelf {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let level = Level::of(window, cx);
        {
            let mut motion = self.motion.borrow_mut();
            if level != Level::Full || window.last_input_was_keyboard() {
                motion.finish();
            } else if !motion.is_resting() {
                motion.advance();
                window.request_animation_frame();
            }
        }
        let is_folded = self.is_folded(window, cx);
        div()
            .id("shelf")
            .track_focus(&self.focus)
            .size_full()
            .px(dp(24.))
            .flex()
            .flex_col()
            .justify_end()
            .when(!is_folded, |this| this.child(self.drawing(level, cx)))
            .child(self.legend(is_folded, has_room(window), cx))
    }
}
