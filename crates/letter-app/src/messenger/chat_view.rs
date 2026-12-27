use std::time::{Duration, Instant};

use gpui::{
    AnyElement, Context, Entity, FontWeight, ListAlignment, ListState, SharedString, Window, div,
    list, prelude::*, px,
};
use letter_mail::{Message, ReplyText};
use rust_i18n::t;

use super::timeline::BubbleContext;
use crate::{
    mail::{attachment_chips, module_actions, module_panel},
    session::{ModuleOutput, Session},
    shared::{
        dates::DateLabel,
        motion::enter,
        palette::Palette,
        ui::{
            Avatar, IconButton, IconName, SmoothScroll, TextField, TextFieldEvent, empty_state,
            linked_text,
        },
    },
};

/// Distance beyond the visible area in which bubbles are laid out in advance.
const OVERDRAW: gpui::Pixels = px(400.);

/// Bubbles scrolled into view later must not replay their arrival.
const ARRIVAL: Duration = Duration::from_millis(500);

/// The open chat with a message field below it.
pub struct ChatView {
    session: Entity<Session>,
    input: Entity<TextField>,
    timeline: ListState,
    /// Account and key of the chat on screen, and its number of messages.
    shown: Option<(String, usize)>,
    smooth: SmoothScroll,
    /// The first bubble that has just appeared, and when.
    arrived: Option<(usize, Instant)>,
}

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
        Self {
            session,
            input,
            smooth: SmoothScroll::list(&timeline),
            timeline,
            shown: None,
            arrived: None,
        }
    }

    fn follow_session(&mut self, session: Entity<Session>, cx: &mut Context<Self>) {
        let state = session.read(cx);
        let shown = state.open_chat.as_ref().map(|open| {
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
                self.arrived = None;
            } else if let Some((_, count)) = &self.shown {
                self.arrived = Some((*count, Instant::now()));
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

    fn send(&mut self, cx: &mut Context<Self>) {
        let body = self.input.read(cx).text().to_owned();
        let input = self.input.clone();
        self.session.update(cx, |session, cx| {
            session.reply(&body, cx, move |cx| {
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
        let entry = div()
            .w_full()
            .px_5()
            .py(px(3.))
            .flex()
            .flex_col()
            .when(context.starts_day, |this| {
                this.child(
                    div().py_2().flex().justify_center().child(
                        div()
                            .px_3()
                            .py(px(3.))
                            .rounded_full()
                            .bg(palette.surface)
                            .text_size(px(12.))
                            .text_color(palette.muted)
                            .child(DateLabel::new(message.sent_at).day()),
                    ),
                )
            })
            .child(
                div()
                    .flex()
                    .when(message.outgoing, |this| this.justify_end())
                    .child(Self::bubble(index, message, context.shows_subject, cx)),
            );
        match self.arrived {
            Some((first, at)) if index >= first && at.elapsed() < ARRIVAL => {
                enter(entry, ("arrival", index), Duration::ZERO, 26.).into_any_element()
            }
            _ => entry.into_any_element(),
        }
    }

    fn bubble(
        index: usize,
        message: &Message,
        shows_subject: bool,
        cx: &Context<Self>,
    ) -> gpui::Div {
        let palette = Palette::of(cx);
        let background = if message.outgoing {
            palette.own_bubble
        } else {
            palette.bubble
        };
        div()
            .max_w(gpui::relative(0.76))
            .px_3()
            .py_2()
            .flex()
            .flex_col()
            .gap_1()
            .rounded(px(14.))
            // The square corner points at whoever wrote the message.
            .map(|this| {
                if message.outgoing {
                    this.rounded_br(px(3.))
                } else {
                    this.rounded_bl(px(3.))
                }
            })
            .bg(background)
            .when(shows_subject, |this| {
                this.child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.accent)
                        .child(message.subject.clone()),
                )
            })
            .child(linked_text(
                ("bubble", index),
                ReplyText::split(&message.body).fresh,
                cx,
            ))
            .children(attachment_chips(&message.attachments, cx))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .text_size(px(11.))
                    .text_color(palette.muted)
                    .child(DateLabel::new(message.sent_at).time()),
            )
    }

    fn header(&self, title: String, key: String, cx: &Context<Self>) -> gpui::Div {
        let palette = Palette::of(cx);
        div()
            .h(px(58.))
            .px_4()
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .bg(palette.surface)
            .border_b_1()
            .border_color(palette.border)
            .child(Avatar::new(title.clone(), key.clone(), px(36.)))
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
                            .text_size(px(12.5))
                            .text_color(palette.muted)
                            .child(key),
                    ),
            )
            .children(module_actions(&self.session, cx))
    }
}

impl Render for ChatView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let Some(open) = &self.session.read(cx).open_chat else {
            return empty_state(IconName::Messages, t!("chat.choose").into_owned(), cx);
        };
        let (title, key) = (open.chat.title.clone(), open.chat.key.clone());
        let chat = SharedString::from(format!("{} {key}", open.chat.account.as_str()));
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.canvas)
            .child(self.header(title, key, cx))
            .children(module_panel(&self.session, cx))
            .child(
                div().flex_1().min_h_0().py_2().child(enter(
                    self.smooth.wrap(
                        list(
                            self.timeline.clone(),
                            cx.processor(|this, index, _, cx| this.entry(index, cx)),
                        )
                        .size_full(),
                    ),
                    chat,
                    Duration::ZERO,
                    16.,
                )),
            )
            .child(
                div()
                    .flex_none()
                    .mx_4()
                    .mb_4()
                    .pl_3()
                    .pr_1()
                    .py_1()
                    .flex()
                    .items_end()
                    .gap_2()
                    .rounded(px(14.))
                    .bg(palette.surface)
                    .border_1()
                    .border_color(palette.border)
                    .child(
                        div()
                            .id("chat-field")
                            .flex_1()
                            .min_w_0()
                            .py(px(7.))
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
