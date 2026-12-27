use gpui::{
    AnyElement, ClipboardItem, Context, Entity, FontWeight, SharedString, Window, div, prelude::*,
    px,
};
use letter_mail::{Attachment, Message, ReplyText};
use rust_i18n::t;

use super::module_panel;
use crate::{
    session::{ModuleOutput, Session},
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{
            Avatar, Button, IconButton, IconName, TextField, TextFieldEvent, empty_state, icon,
            linked_text,
        },
    },
};

/// The open thread with a reply field below it.
pub struct Reader {
    pub(super) session: Entity<Session>,
    reply: Entity<TextField>,
    /// Thread the reply text belongs to.
    thread_key: Option<String>,
}

impl Reader {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, Self::follow_session).detach();
        let reply = cx.new(|cx| TextField::new(t!("mail.reply_placeholder"), cx).multiline(false));
        cx.subscribe(&reply, |this, _, event: &TextFieldEvent, cx| {
            if *event == TextFieldEvent::Submitted {
                this.send(cx);
            }
            cx.notify();
        })
        .detach();
        Self {
            session,
            reply,
            thread_key: None,
        }
    }

    fn follow_session(&mut self, session: Entity<Session>, cx: &mut Context<Self>) {
        let key = session
            .read(cx)
            .thread
            .first()
            .map(|message| message.thread_key.clone());
        if key != self.thread_key {
            self.thread_key = key;
            self.reply.update(cx, |reply, cx| reply.set_text("", cx));
        }
        if !session.read(cx).is_messenger()
            && let Some(ModuleOutput::Reply(text)) = session.read(cx).module_output.clone()
        {
            self.reply.update(cx, |reply, cx| reply.set_text(&text, cx));
            session.update(cx, Session::close_module_output);
        }
        cx.notify();
    }

    fn send(&mut self, cx: &mut Context<Self>) {
        let body = self.reply.read(cx).text().to_owned();
        let reply = self.reply.clone();
        self.session.update(cx, |session, cx| {
            session.reply(&body, cx, move |cx| {
                reply.update(cx, |reply, cx| reply.set_text("", cx));
            });
        });
    }

    fn message(&self, index: usize, message: &Message, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let text = ReplyText::split(&message.body);
        let recipients = message
            .recipients
            .iter()
            .map(|person| person.display_name())
            .collect::<Vec<_>>()
            .join(", ");
        let body = message.body.clone();
        div()
            .py_4()
            .flex()
            .gap_3()
            .when(index > 0, |this| {
                this.border_t_1().border_color(palette.border)
            })
            .child(Avatar::new(
                message.from.display_name().to_owned(),
                message.from.email.clone(),
                px(36.),
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(message.from.display_name().to_owned()),
                            )
                            // The address is always visible: a name proves nothing.
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(12.5))
                                    .text_color(palette.muted)
                                    .child(message.from.email.clone()),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(px(12.5))
                                    .text_color(palette.muted)
                                    .child(DateLabel::new(message.sent_at).full()),
                            )
                            .child(
                                IconButton::new(("copy", index), IconName::Copy, t!("action.copy"))
                                    .on_click(move |_, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            body.clone(),
                                        ));
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.5))
                            .text_color(palette.muted)
                            .child(t!("mail.to", names = recipients).into_owned()),
                    )
                    .child(
                        div()
                            .pt_2()
                            .max_w(px(720.))
                            .line_height(gpui::relative(1.55))
                            .child(linked_text(("body", index), text.fresh, cx)),
                    )
                    .children(attachment_chips(&message.attachments, cx)),
            )
            .into_any_element()
    }

    fn reply_box(&self, cx: &mut Context<Self>) -> gpui::Div {
        let is_empty = self.reply.read(cx).text().trim().is_empty();
        div()
            .flex_none()
            .px_5()
            .py_3()
            .flex()
            .items_end()
            .gap_2()
            .border_t_1()
            .border_color(Palette::of(cx).border)
            .child(
                div()
                    .id("reply-field")
                    .flex_1()
                    .min_w_0()
                    .max_h(px(220.))
                    .overflow_y_scroll()
                    .child(self.reply.clone()),
            )
            .child(
                Button::new("send-reply", t!("action.send"))
                    .icon(IconName::Send)
                    .primary()
                    .disabled(is_empty)
                    .on_click(cx.listener(|this, _, _, cx| this.send(cx))),
            )
    }
}

/// Names and sizes of attached files.
pub fn attachment_chips(attachments: &[Attachment], cx: &gpui::App) -> Option<gpui::Div> {
    let palette = Palette::of(cx);
    (!attachments.is_empty()).then(|| {
        div()
            .pt_2()
            .flex()
            .flex_wrap()
            .gap_2()
            .children(attachments.iter().map(|attachment| {
                let size = t!("mail.kilobytes", size = attachment.size.div_ceil(1024));
                div()
                    .px_2()
                    .py_1()
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded(px(7.))
                    .border_1()
                    .border_color(palette.border)
                    .text_size(px(12.5))
                    .child(icon(IconName::Paperclip, px(14.), palette.muted))
                    .child(attachment.name.clone())
                    .child(div().text_color(palette.muted).child(size.into_owned()))
            }))
    })
}

impl Render for Reader {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let session = self.session.read(cx);
        let Some(selected) = session.selected_message().cloned() else {
            return empty_state(IconName::Mail, t!("mail.choose").into_owned(), cx);
        };
        let thread = session.thread.clone();
        let subject: SharedString = if selected.subject.is_empty() {
            t!("mail.no_subject").into_owned().into()
        } else {
            selected.subject.clone().into()
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.toolbar(&selected, cx))
            .children(module_panel(&self.session, cx))
            .child(
                div()
                    .id(SharedString::from(selected.thread_key.clone()))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_5()
                    .pt_4()
                    .child(
                        div()
                            .pb_2()
                            .text_size(px(21.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(gpui::relative(1.25))
                            .child(subject),
                    )
                    .children(
                        thread
                            .iter()
                            .enumerate()
                            .map(|(index, message)| self.message(index, message, cx)),
                    ),
            )
            .child(self.reply_box(cx))
    }
}
