use gpui::{Context, Div, SharedString, Stateful, Window, div, prelude::*, px};
use letter_mail::AnswerTo;
use rust_i18n::t;

use super::{Answer, CONTEXT, Place};
use crate::{
    mail::{
        accept_files, attach_button,
        attachments::paste_files,
        composer::{InsertReply, SendLater},
        writing::{
            Editor, choose_reply, later_button, plan_line, reply_button, send_words, stopped_line,
            to_next_blank,
        },
    },
    shared::{
        keys::shortcut,
        palette::Palette,
        plural::plural,
        ui::{
            Button, Chip, IconButton, IconName, TypeScale, dp, text_field::Submit, writing_tools,
        },
    },
    workspace::FocusNext,
};

impl Answer {
    /// From whom and to whom, always in sight before anything is sent.
    fn head(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let draft = self.base.as_ref().map(|letter| &letter.draft);
        let names = draft.map(|draft| {
            let names = draft.recipients().map(|person| person.display_name());
            names.collect::<Vec<_>>().join(", ")
        });
        let count = self.prepared.as_ref().map(|it| it.all.recipients().count());
        let count = count.filter(|count| *count > 1 && self.place == Place::Reader);
        let everybody = count.map(|count| {
            let is_all = self.to == AnswerTo::All;
            let to = if is_all { AnswerTo::One } else { AnswerTo::All };
            Chip::new(
                "reply-to-all",
                plural("compose.to_all", count as u64),
                is_all,
                cx.listener(move |this, _, _, cx| this.address_to(to, cx)),
            )
            .icon(IconName::ReplyAll)
        });
        let larger = IconButton::new("enlarge", IconName::Enlarge, t!("compose.enlarge"))
            .on_click(cx.listener(|this, _, _, cx| this.enlarge(cx)));
        div()
            .w_full()
            .flex()
            .items_center()
            .gap(dp(8.))
            .type_body()
            .child(
                div()
                    .flex_initial()
                    .min_w_0()
                    .child(self.tools.sender.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(dp(140.))
                    .truncate()
                    .text_color(palette.muted)
                    .children(names.map(|names| {
                        SharedString::from(t!("compose.to_names", names = names).into_owned())
                    })),
            )
            .children(everybody)
            .child(larger)
    }

    /// What is kept, once there is something.
    fn field(&self) -> Stateful<Div> {
        div()
            .id("reply-field")
            .flex_1()
            .min_w_0()
            .max_h(px(220.))
            .when(self.place == Place::Chat, |this| this.py(dp(4.)))
            .overflow_y_scroll()
            .child(self.text.clone())
    }

    fn send_button(&self, is_ready: bool, cx: &Context<Self>) -> gpui::AnyElement {
        let review = self.tools.review.read(cx);
        let is_held = review.may_be_passed() && is_ready;
        if self.place == Place::Chat && !is_held {
            return IconButton::new("send-chat", IconName::Send, t!("action.send"))
                .on_click(cx.listener(|this, _, _, cx| this.send(cx)))
                .into_any_element();
        }
        Button::new("send-reply", send_words(self, is_held))
            .icon(IconName::Send)
            .key(shortcut("↵"))
            .primary()
            .disabled(!is_ready)
            .on_click(cx.listener(|this, _, _, cx| this.send(cx)))
            .into_any_element()
    }
}

impl Render for Answer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let stopped = self.stopped_answer(cx).filter(|_| self.is_empty(cx));
        if let Some(letter) = stopped {
            return stopped_line(&self.session, letter, 0, cx);
        }
        let has_files = !self.tools.files.read(cx).is_empty();
        let has_letter = !self.is_empty(cx);
        let is_ready = self.is_ready(cx);
        let is_chat = self.place == Place::Chat;
        let is_writing = has_letter || gpui::Focusable::focus_handle(self, cx).is_focused(window);
        let shows_head = is_chat || is_writing;
        let has_lines = self.tools.review.read(cx).has_lines() && has_letter;
        let surface = accept_files(div(), &self.tools.files, cx);
        // Also from a button or a chip.
        let send = cx.listener(|this, _: &Submit, window: &mut Window, cx| {
            if window.modifiers().secondary(cx) {
                cx.stop_propagation();
                this.send(cx);
            }
        });
        paste_files(surface, &self.tools.files)
            .key_context(CONTEXT)
            .capture_action(send)
            .on_action(cx.listener(|this, _: &InsertReply, _, cx| choose_reply(this, cx)))
            .on_action(cx.listener(|this, _: &FocusNext, window, cx| {
                if !to_next_blank(this, window, cx) {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &SendLater, _, cx| {
                if this.is_ready(cx) {
                    this.ask_time(cx);
                }
            }))
            .w_full()
            .flex()
            .flex_wrap()
            .items_end()
            .gap(dp(8.))
            .when(shows_head, |this| this.child(self.head(cx)))
            .when(has_lines, |this| this.child(self.tools.review.clone()))
            .when(has_letter, |this| {
                this.child(div().w_full().child(self.tools.after.clone()))
            })
            .when(has_letter, |this| this.children(plan_line(self, cx)))
            .when(is_writing, |this| this.children(self.below(cx)))
            .when(has_files, |this| {
                this.child(div().w_full().child(self.tools.files.clone()))
            })
            .map(|this| {
                let tools = div().flex().items_center().gap(dp(2.));
                let tools = tools.child(attach_button(&self.tools.files));
                if !is_writing || is_chat {
                    let send = self.send_button(is_ready, cx);
                    return this.child(tools).child(self.field()).child(send);
                }
                // Whoever writes has the whole width for the text.
                this.child(self.field().w_full().flex_none())
                    .child(tools.child(writing_tools(&self.text, cx).child(reply_button(cx))))
                    .child(div().flex_1())
                    .child(later_button(is_ready, cx))
                    .child(self.send_button(is_ready, cx))
            })
            .into_any_element()
    }
}
