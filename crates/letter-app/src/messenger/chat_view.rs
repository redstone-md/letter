use gpui::{
    AnyElement, Context, Entity, FontWeight, ListAlignment, ListState, Window, div, list,
    prelude::*, px,
};
use rust_i18n::t;

use super::{bubble::bubble, timeline::BubbleContext};
use crate::{
    mail::{Answers, AttachmentTray, accept_files, attach_button, module_actions, module_panel},
    session::{AfterSending, ModuleOutput, Session},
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
    answers: Answers,
    timeline: ListState,
    /// Account and key of the chat on screen, and its number of messages.
    shown: Option<(String, usize)>,
    smooth: SmoothScroll,
}

fn key_of(shown: &Option<(String, usize)>) -> Option<&str> {
    shown.as_ref().map(|(key, _)| key.as_str())
}

impl ChatView {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, Self::follow_session).detach();
        let input = cx.new(|cx| {
            TextField::new("chat.placeholder", cx)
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
            answers: Answers::new(input, files),
            smooth: SmoothScroll::list(&timeline),
            timeline,
            shown: None,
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
            let (from, to) = (key_of(&self.shown), key_of(&shown));
            if from != to {
                self.answers.turn(from, to, &session, cx);
            }
            self.smooth.stop();
            self.timeline
                .reset(shown.as_ref().map_or(0, |(_, count)| *count));
            self.shown = shown;
        }
        if let Some(text) = suggestion {
            let input = &self.answers.field;
            input.update(cx, |input, cx| input.set_text(&text, cx));
            session.update(cx, Session::close_module_output);
        }
        cx.notify();
    }

    fn send(&mut self, cx: &mut Context<Self>) {
        let body = self.answers.field.read(cx).text().to_owned();
        let paths = self.answers.files.read(cx).paths();
        let (view, chat) = (cx.weak_entity(), key_of(&self.shown).map(str::to_owned));
        self.session.update(cx, |session, cx| {
            session.reply(&body, paths, AfterSending::Keep, cx, move |cx| {
                let sent = view.update(cx, |view, cx| {
                    let open = key_of(&view.shown);
                    view.answers.sent(chat.as_deref(), open, cx);
                });
                // Without a window there is no field to empty.
                sent.ok();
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
        div()
            .w_full()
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
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let Some(open) = &self.session.read(cx).mail.open_chat else {
            return empty_state(IconName::Messages, t!("chat.choose").into_owned(), cx);
        };
        let (title, key) = (open.chat.title.clone(), open.chat.key.clone());
        let has_files = !self.answers.files.read(cx).is_empty();
        accept_files(div(), &self.answers.files, cx)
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
                        this.child(div().w_full().p_1().child(self.answers.files.clone()))
                    })
                    .child(attach_button(&self.answers.files))
                    .child(
                        div()
                            .id("chat-field")
                            .flex_1()
                            .min_w_0()
                            .py(dp(4.))
                            .max_h(px(180.))
                            .overflow_y_scroll()
                            .child(self.answers.field.clone()),
                    )
                    .child(
                        IconButton::new("send-chat", IconName::Send, t!("action.send"))
                            .on_click(cx.listener(|this, _, _, cx| this.send(cx))),
                    ),
            )
    }
}
