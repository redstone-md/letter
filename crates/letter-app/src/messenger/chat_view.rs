use std::{cell::RefCell, collections::HashMap, rc::Rc};

use gpui::{
    AnyElement, App, Bounds, Context, Entity, FontWeight, ListAlignment, ListOffset, ListState,
    Pixels, Task, Window, canvas, div, list, prelude::*, px,
};
use letter_mail::MessageId;
use rust_i18n::t;

use super::{bubble::bubble, pending::pending_bubble, timeline::BubbleContext};
use crate::{
    attention::changed,
    mail::{Answer, Place, accept_files, module_actions, module_panel},
    session::{Page, Session, seeing::LOOKED_AT, writing::Pending},
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{Avatar, IconName, SmoothScroll, TypeScale, dp, empty_state},
    },
};

/// Distance beyond the visible area in which bubbles are laid out in advance.
const OVERDRAW: gpui::Pixels = px(400.);

/// The open chat with a message field below it.
pub struct ChatView {
    session: Entity<Session>,
    answer: Entity<Answer>,
    timeline: ListState,
    /// Account and key of the chat on screen, and its number of messages.
    shown: Option<(String, usize)>,
    ids: Vec<MessageId>,
    /// Letters to this chat that are not out, below its messages.
    pending: Vec<Pending>,
    reading: Task<()>,
    pub smooth: SmoothScroll,
    /// The part of the chat that is looked at, and what waits until that was
    /// long enough to count as read.
    looked_at: Option<(LookedAt, Task<()>)>,
    /// Where the bubbles of the last frame are, also those beyond its edges.
    places: Places,
}

type Places = Rc<RefCell<HashMap<MessageId, Bounds<Pixels>>>>;

/// The chat with its number of messages, how many of them have their text, and
/// how far it is scrolled.
type LookedAt = (Option<(String, usize)>, usize, ListOffset);

impl ChatView {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, Self::follow_session).detach();
        let timeline = ListState::new(0, ListAlignment::Bottom, OVERDRAW);
        let answer = cx.new(|cx| Answer::new(session.clone(), Place::Chat, cx));
        Self {
            session,
            answer,
            smooth: SmoothScroll::list(&timeline),
            timeline,
            shown: None,
            ids: Vec::new(),
            pending: Vec::new(),
            reading: Task::ready(()),
            looked_at: None,
            places: Places::default(),
        }
    }

    fn follow_session(&mut self, session: Entity<Session>, cx: &mut Context<Self>) {
        let state = session.read(cx);
        let shown = state.mail.open_chat.as_ref().map(|open| {
            let key = format!("{} {}", open.chat.account.as_str(), open.chat.key);
            (key, open.messages.len())
        });
        if shown != self.shown {
            let ids: Vec<_> = state.open_messages().iter().map(|it| it.id).collect();
            let key = |shown: &Option<(String, usize)>| shown.as_ref().map(|(key, _)| key.clone());
            if key(&shown) == key(&self.shown) {
                // Whoever reads further up stays there.
                let (range, count) = changed(&self.ids, &ids);
                self.timeline.splice(range, count);
            } else {
                self.smooth.stop();
                self.timeline.reset(ids.len());
                self.pending.clear();
            }
            self.shown = shown;
            self.ids = ids;
        }
        let unsent = session.read(cx).unsent_ids_here();
        if !unsent
            .iter()
            .eq(self.pending.iter().map(|letter| &letter.id))
        {
            self.read_pending(cx);
        }
        let is_here = session.read(cx).is_messenger();
        let chat = self.shown.as_ref().filter(|_| is_here);
        let chat = chat.map(|(key, _)| key.clone());
        self.answer.update(cx, |answer, cx| answer.follow(chat, cx));
        if is_here {
            session.update(cx, Session::translate_chat);
        }
        cx.notify();
    }

    fn read_pending(&mut self, cx: &mut Context<Self>) {
        let read = self
            .session
            .update(cx, |session, cx| session.read_pending(cx));
        self.reading = cx.spawn(async move |this, cx| {
            let pending = read.await;
            this.update(cx, |this, cx| {
                let count = this.shown.as_ref().map_or(0, |(_, count)| *count);
                let end = count..this.timeline.item_count();
                this.timeline.splice(end, pending.len());
                this.pending = pending;
                cx.notify();
            })
            .ok();
        });
    }

    /// Mail that stands on the screen for a moment is read. A window in the
    /// background shows it to nobody.
    fn watch_reader(&mut self, window: &Window, cx: &Context<Self>) {
        let session = self.session.read(cx);
        let messages = session.open_messages().iter();
        let texts = messages.filter(|it| it.has_text_here()).count();
        let place = (
            self.shown.clone(),
            texts,
            self.timeline.logical_scroll_top(),
        );
        let is_seen = session.page == Page::Mail && window.is_window_active();
        if !is_seen {
            self.looked_at = None;
        } else if self.looked_at.as_ref().is_none_or(|(at, _)| *at != place) {
            let waiting = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(LOOKED_AT).await;
                this.update(cx, Self::note_read).ok();
            });
            self.looked_at = Some((place, waiting));
        }
    }

    /// A mail whose text is still on the server shows nothing to read, nor does
    /// a page that the user left, which is not drawn again and stops no clock.
    fn note_read(&mut self, cx: &mut Context<Self>) {
        if self.session.read(cx).page != Page::Mail {
            self.looked_at = None;
            return;
        }
        let screen = self.timeline.viewport_bounds();
        let places = self.places.borrow();
        let is_shown = |id| places.get(id).is_some_and(|at| at.intersects(&screen));
        let messages = self.session.read(cx).open_messages().iter();
        let shown = messages.filter(|it| it.has_text_here() && is_shown(&it.id));
        let shown: Vec<_> = shown.map(|it| it.id).collect();
        drop(places);
        self.session
            .update(cx, |session, cx| session.mark_seen(&shown, cx));
    }

    /// Below the last message: what is not out.
    fn pending_entry(&self, index: usize, cx: &Context<Self>) -> Option<AnyElement> {
        let letter = self.pending.get(index)?;
        let leaving = self.session.read(cx).leaving(letter.id)?;
        let bubble = pending_bubble(index, letter, leaving, &self.session, cx);
        let row = div().w_full().px(dp(24.)).py(dp(3.));
        Some(row.flex().justify_end().child(bubble).into_any_element())
    }

    fn entry(&self, index: usize, cx: &Context<Self>) -> AnyElement {
        let messages = self.session.read(cx).open_messages();
        let Some(message) = messages.get(index) else {
            let pending = self.pending_entry(index - messages.len(), cx);
            return pending.unwrap_or_else(|| div().into_any_element());
        };
        let previous = index.checked_sub(1).and_then(|index| messages.get(index));
        let context = BubbleContext::new(previous, message);
        let palette = Palette::of(cx);
        let (places, id) = (self.places.clone(), message.id);
        let note = move |place, _: &mut Window, _: &mut App| {
            places.borrow_mut().insert(id, place);
        };
        div()
            .w_full()
            .relative()
            .child(canvas(note, |_, (), _, _| {}).absolute().size_full())
            .px(dp(24.))
            .py(dp(3.))
            .flex()
            .flex_col()
            .when(context.starts_day, |this| {
                this.child(
                    div().py_2().flex().justify_center().child(
                        div()
                            .type_note()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(palette.muted)
                            .child(DateLabel::new(message.sent_at).day_heading()),
                    ),
                )
            })
            .child(
                div()
                    .flex()
                    .when(message.outgoing, |this| this.justify_end())
                    .child(bubble(
                        index,
                        message,
                        context.shows_subject,
                        &self.session,
                        cx,
                    )),
            )
            .into_any_element()
    }

    fn header(&self, title: String, key: String, cx: &Context<Self>) -> gpui::Div {
        let palette = Palette::of(cx);
        div()
            .h(dp(52.))
            .px(dp(24.))
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(12.))
            .border_b_1()
            .border_color(palette.border)
            .child(Avatar::new(title.clone(), 32.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(
                        div()
                            .truncate()
                            .type_note()
                            .text_color(palette.muted)
                            .child(key),
                    ),
            )
            .children(module_actions(&self.session, cx))
    }
}

impl Render for ChatView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.watch_reader(window, cx);
        self.places.borrow_mut().clear();
        let palette = Palette::of(cx);
        let Some(open) = &self.session.read(cx).mail.open_chat else {
            return empty_state(IconName::Messages, t!("chat.choose").into_owned(), cx);
        };
        let (title, key) = (open.chat.title.clone(), open.chat.key.clone());
        accept_files(div(), self.answer.read(cx).tray(), cx)
            .size_full()
            .flex()
            .flex_col()
            .type_body()
            .child(self.header(title, key, cx))
            .children(module_panel(&self.session, cx))
            .child(
                div().flex_1().min_h_0().py(dp(8.)).child(
                    self.smooth.wrap(
                        list(
                            self.timeline.clone(),
                            cx.processor(|this, index, _, cx| this.entry(index, cx)),
                        )
                        .size_full(),
                    ),
                ),
            )
            .child(
                div()
                    .flex_none()
                    .mx(dp(24.))
                    .mb(dp(16.))
                    .p(dp(8.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(palette.bar)
                    .child(self.answer.clone()),
            )
    }
}
