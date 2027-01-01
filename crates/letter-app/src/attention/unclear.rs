//! Unclear mail, one item at a time (section 7.3).

mod mail;

use std::{collections::HashMap, sync::Arc};

use gpui::{AnyElement, Context, Div, Entity, ScrollHandle, Window, div, prelude::*};
use letter_attention::{Place, ReturnItem};
use letter_mail::MessageId;
use rust_i18n::t;

use super::{
    action_bar::Decision,
    group_words::group_words,
    links::TextLink,
    new_rows::show_new,
    page_top::page_top,
    unclear_group::GroupRow,
    unclear_row::decisions,
    unclear_text::{Excerpt, read_excerpt},
};
use crate::{
    session::{
        Page, Session,
        attention_state::{Board, Unclear, UnclearEntry, UnclearRow},
    },
    shared::{
        palette::Palette,
        plural::{grouped, plural},
        ui::{Button, IconName, SmoothScroll, TypeScale, dp, empty_state},
    },
    welcome::tour::{Target, marked},
    workspace::OpenCurrent,
};

/// Mails whose text is read before the user gets there.
const AHEAD: usize = 2;

pub struct UnclearPage {
    session: Entity<Session>,
    texts: HashMap<MessageId, Excerpt>,
    /// The board the texts were read for.
    board: Arc<Board>,
    shown: Option<ReturnItem>,
    scroll: ScrollHandle,
    pub smooth: SmoothScroll,
}

impl UnclearPage {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, Self::follow_session).detach();
        let scroll = ScrollHandle::new();
        Self {
            session,
            texts: HashMap::new(),
            board: Arc::default(),
            shown: None,
            smooth: SmoothScroll::new(&scroll),
            scroll,
        }
    }

    fn follow_session(&mut self, session: Entity<Session>, cx: &mut Context<Self>) {
        let state = session.read(cx);
        if state.page != Page::Unclear {
            return;
        }
        let cursor = state.attention.cursor.clone();
        let board = state.attention.board.clone();
        let is_new = !Arc::ptr_eq(&board, &self.board);
        if is_new || cursor != self.shown {
            if cursor != self.shown {
                self.smooth.stop();
                self.scroll.set_offset(gpui::Point::default());
            }
            self.shown = cursor;
            self.board = board;
            self.read_texts(is_new, cx);
        }
        cx.notify();
    }

    /// Reads the text of the current mail and of the next ones. After a change
    /// of the board they are read again, because a text may have arrived.
    fn read_texts(&mut self, again: bool, cx: &mut Context<Self>) {
        let rows = self.session.read(cx).attention.unclear_rows();
        self.texts
            .retain(|id, _| rows.iter().any(|row| row.id == *id));
        let index = self.position(&rows).unwrap_or_default();
        let wanted: Vec<_> = rows
            .into_iter()
            .skip(index)
            .take(AHEAD + 1)
            .filter(|row| again || !self.texts.contains_key(&row.id))
            .collect();
        if wanted.is_empty() {
            return;
        }
        let store = self.session.read(cx).services.store.clone();
        let reading = cx.background_spawn(async move {
            let read = |row: UnclearRow| (row.id, read_excerpt(&store, row.id, &row.reasons));
            wanted.into_iter().map(read).collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let texts = reading.await;
            this.update(cx, |page, cx| {
                page.texts.extend(texts);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// What came before the start date is one line and not in the numbers.
    fn older(&self, count: u64) -> Option<TextLink> {
        let words = t!("unclear.older", count = grouped(count)).into_owned();
        let session = self.session.clone();
        (count > 0).then(|| {
            TextLink::new("older-unclear", words, move |_, _, cx| {
                session.update(cx, |session, cx| session.open_place(Place::Unclear, cx));
            })
        })
    }

    fn position(&self, rows: &[UnclearRow]) -> Option<usize> {
        let ReturnItem::Mail(shown) = self.shown.as_ref()? else {
            return None;
        };
        rows.iter().position(|row| &row.key == shown)
    }

    /// Mails of one kind, with a decision for each.
    fn group(&self, entry: &UnclearEntry, cx: &mut Context<Self>) -> AnyElement {
        let (who, words) = group_words(entry).unwrap_or_default();
        let count = entry.rows.len() as u64;
        let whole = entry.can_be_finished().then(|| {
            let session = self.session.clone();
            Button::new("finish-group", plural("unclear.finish", count)).on_click(
                move |event, _, cx| {
                    // The next group stands under the second click.
                    if event.click_count() < 2 {
                        session.update(cx, Session::finish_group);
                    }
                },
            )
        });
        let title = div().type_title().child(words);
        let names = div()
            .truncate()
            .type_body()
            .text_color(Palette::of(cx).muted)
            .child(who);
        let head = div()
            .px(dp(24.))
            .pt(dp(20.))
            .pb(dp(12.))
            .flex()
            .items_center()
            .gap(dp(16.))
            .child(div().flex_1().min_w_0().child(title).child(names))
            .children(whole);
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(head)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(GroupRow::list(&self.session, entry)),
            )
            .into_any_element()
    }

    fn foot(
        &self,
        item: &ReturnItem,
        row: &UnclearRow,
        next: &[UnclearRow],
        cx: &Context<Self>,
    ) -> Div {
        let palette = Palette::of(cx);
        let session = &self.session;
        let why = {
            let session = session.clone();
            move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut gpui::App| {
                session.update(cx, Session::explain_current);
            }
        };
        let next = if next.is_empty() {
            t!("unclear.last").into_owned()
        } else {
            let names: Vec<_> = next.iter().map(|row| row.who.as_str()).collect();
            t!("unclear.next", names = names.join(", ")).into_owned()
        };
        div()
            .flex_none()
            .px(dp(24.))
            .py(dp(14.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(dp(8.))
            .border_t_1()
            .border_color(palette.border)
            .bg(palette.raised)
            .children(decisions(row).map(|decision| {
                let button = decision.button(session, item);
                if decision == Decision::NeedsMe {
                    marked(Target::NeedsMe, button, cx).into_any_element()
                } else {
                    button.into_any_element()
                }
            }))
            .child(div().w(dp(8.)))
            .child(Button::new("why", t!("act.why")).key("W").on_click(why))
            .child(
                Button::new("whole", t!("unclear.whole"))
                    .key("Enter")
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenCurrent), cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(dp(120.))
                    .truncate()
                    .text_right()
                    .type_body()
                    .text_color(palette.muted)
                    .child(next),
            )
    }
}

/// "Still loading: 40", mails without a text to decide about.
pub(super) fn loading_words(unclear: &Unclear) -> Option<String> {
    let count = Some(unclear.loading).filter(|count| *count > 0)?;
    Some(t!("unclear.loading", count = grouped(count)).into_owned())
}

fn position_words(index: usize, total: u64) -> String {
    let index = grouped(index as u64 + 1);
    t!("unclear.position", index = index, total = grouped(total)).into_owned()
}

impl Render for UnclearPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.session.read(cx);
        let board = state.attention.board.clone();
        let total = board
            .unclear
            .ready()
            .max(state.attention.laid.unclear.ready());
        let loading = loading_words(&board.unclear);
        let cursor = state.attention.cursor.clone();
        self.shown.clone_from(&cursor);
        let rows = state.attention.unclear_rows();
        let position = self.position(&rows);
        let count = position.map(|index| position_words(index, total));
        let sorting = state
            .attention
            .judging
            .is_going_on()
            .then(|| t!("unclear.sorting").into_owned());
        let count = [count, loading.clone(), sorting].into_iter().flatten();
        let count = Some(count.collect::<Vec<_>>().join(" · ")).filter(|it| !it.is_empty());
        let page = div().size_full().flex().flex_col().type_body().child(
            page_top(&self.session, t!("place.unclear").into_owned(), count, cx)
                .child(div().flex_1())
                .children(show_new(&self.session, cx))
                .children(self.older(board.unclear.older)),
        );
        let (Some(item), Some(index)) = (cursor, position) else {
            let nothing = loading.unwrap_or_else(|| t!("unclear.nothing").into_owned());
            return page.child(empty_state(IconName::Check, nothing, cx));
        };
        let entry = state.attention.unclear_on_screen(&item);
        let entry = entry.map(|(entry, _)| entry);
        let entry = entry.filter(|entry| entry.rows.len() > 1);
        let body = match entry {
            Some(entry) => self.group(&entry, cx),
            None => self.single(&rows[index], window, cx),
        };
        let next: Vec<_> = rows.iter().skip(index + 1).take(AHEAD).cloned().collect();
        page.child(div().flex_1().min_h_0().child(body))
            .child(self.foot(&item, &rows[index], &next, cx))
    }
}
