use std::{cell::RefCell, collections::HashMap, rc::Rc};

use gpui::{
    AnyElement, App, Bounds, Context, Entity, FontWeight, ListAlignment, ListOffset, ListState,
    Pixels, Task, Window, canvas, div, list, prelude::*, px,
};
use letter_mail::MessageId;
use rust_i18n::t;

use super::{bubble::bubble, timeline::BubbleContext};
use crate::{
    mail::{AttachmentTray, accept_files, attach_button, module_actions, module_panel},
    session::{AfterSending, ModuleOutput, Page, Session, seeing::LOOKED_AT},
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{
            Avatar, IconButton, IconName, SmoothScroll, TextField, TextFieldEvent, TypeScale, dp,
            empty_state,
        },
    },
};

/// Distance beyond the visible area in which bubbles are laid out in advance.
const OVERDRAW: gpui::Pixels = px(400.);

/// The open chat with a message field below it.
pub struct ChatView {
    session: Entity<Session>,
    input: Entity<TextField>,
    files: Entity<AttachmentTray>,
    timeline: ListState,
    /// Account and key of the chat on screen, and its number of messages.
    shown: Option<(String, usize)>,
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
        let input = cx.new(|cx| {
            TextField::new(t!("chat.placeholder"), cx)
                .multiline(true)
                .frameless()
        });
        cx.subscribe(&input, |this, _, event: &TextFieldEvent, cx| {
            if *event == TextFieldEvent::Submitted {
                this.send(cx);
            }
        })
        .detach();
        let timeline = ListState::new(0, ListAlignment::Bottom, OVERDRAW);
        let files = cx.new(|_| AttachmentTray::new(session.clone()));
        cx.observe(&files, |_, _, cx| cx.notify()).detach();
        Self {
            session,
            files,
            input,
            smooth: SmoothScroll::list(&timeline),
            timeline,
            shown: None,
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
        let suggestion = match &state.module_output {
            Some(ModuleOutput::Reply(text)) if state.is_messenger() => Some(text.clone()),
            _ => None,
        };
        if shown != self.shown {
            let chat = |shown: &Option<(String, usize)>| shown.as_ref().map(|(key, _)| key.clone());
            if chat(&shown) != chat(&self.shown) {
                self.input.update(cx, |input, cx| input.set_text("", cx));
                self.files.update(cx, AttachmentTray::clear);
            }
            self.smooth.stop();
            self.timeline
                .reset(shown.as_ref().map_or(0, |(_, count)| *count));
            self.shown = shown;
        }
        if let Some(text) = suggestion {
            self.input.update(cx, |input, cx| input.set_text(&text, cx));
            session.update(cx, Session::close_module_output);
        }
        cx.notify();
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

    /// A mail whose text is still on the server shows nothing to read.
    fn note_read(&mut self, cx: &mut Context<Self>) {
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

    fn send(&mut self, cx: &mut Context<Self>) {
        let body = self.input.read(cx).text().to_owned();
        let (input, files) = (self.input.clone(), self.files.clone());
        let paths = files.read(cx).paths();
        self.session.update(cx, |session, cx| {
            session.reply(&body, paths, AfterSending::Keep, cx, move |cx| {
                files.update(cx, AttachmentTray::clear);
                input.update(cx, |input, cx| input.set_text("", cx));
            });
        });
    }

    fn entry(&self, index: usize, cx: &Context<Self>) -> AnyElement {
        let messages = self.session.read(cx).open_messages();
        let Some(message) = messages.get(index) else {
            return div().into_any_element();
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
        let has_files = !self.files.read(cx).is_empty();
        accept_files(div(), &self.files, cx)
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
                    .p(dp(4.))
                    .flex()
                    .flex_wrap()
                    .items_end()
                    .gap(dp(8.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(palette.bar)
                    .when(has_files, |this| {
                        this.child(div().w_full().p_1().child(self.files.clone()))
                    })
                    .child(attach_button(&self.files))
                    .child(
                        div()
                            .id("chat-field")
                            .flex_1()
                            .min_w_0()
                            .py(dp(4.))
                            .max_h(px(180.))
                            .overflow_y_scroll()
                            .child(self.input.clone()),
                    )
                    .child(
                        IconButton::new("send-chat", IconName::Send, t!("action.send"))
                            .on_click(cx.listener(|this, _, _, cx| this.send(cx))),
                    ),
            )
    }
}
