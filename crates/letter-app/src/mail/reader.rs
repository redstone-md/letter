use std::{collections::HashSet, time::Duration};

use gpui::{Context, Entity, FontWeight, ScrollHandle, SharedString, Window, div, prelude::*, px};
use letter_mail::MessageId;
use rust_i18n::t;

use super::{AttachmentTray, accept_files, attach_button, letters::Letters, module_panel};
use crate::{
    session::{ModuleOutput, Session},
    shared::{
        motion::enter,
        palette::Palette,
        ui::{Button, IconName, SmoothScroll, TextField, TextFieldEvent, empty_state},
    },
};

/// Longer lines are tiring to read.
const COLUMN: f32 = 860.;

/// The open thread with a reply field below it.
pub struct Reader {
    pub(super) session: Entity<Session>,
    reply: Entity<TextField>,
    files: Entity<AttachmentTray>,
    /// Thread the reply text belongs to.
    thread_key: Option<String>,
    /// Earlier messages the user asked to see.
    pub(super) unfolded: HashSet<MessageId>,
    pub(super) letters: Letters,
    scroll: ScrollHandle,
    smooth: SmoothScroll,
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
        let files = cx.new(|_| AttachmentTray::new(session.clone()));
        cx.observe(&files, |_, _, cx| cx.notify()).detach();
        let scroll = ScrollHandle::new();
        Self {
            session,
            files,
            reply,
            thread_key: None,
            unfolded: HashSet::new(),
            letters: Letters::default(),
            smooth: SmoothScroll::new(&scroll),
            scroll,
        }
    }

    fn follow_session(&mut self, session: Entity<Session>, cx: &mut Context<Self>) {
        let key = session
            .read(cx)
            .mail
            .thread
            .first()
            .map(|message| message.thread_key.clone());
        if key != self.thread_key {
            self.thread_key = key;
            self.unfolded.clear();
            self.letters = Letters::default();
            self.smooth.stop();
            self.scroll.set_offset(gpui::Point::default());
            self.reply.update(cx, |reply, cx| reply.set_text("", cx));
            self.files.update(cx, AttachmentTray::clear);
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
        let (reply, files) = (self.reply.clone(), self.files.clone());
        let paths = files.read(cx).paths();
        self.session.update(cx, |session, cx| {
            session.reply(&body, paths, cx, move |cx| {
                files.update(cx, AttachmentTray::clear);
                reply.update(cx, |reply, cx| reply.set_text("", cx));
            });
        });
    }

    fn reply_box(&self, cx: &mut Context<Self>) -> gpui::Div {
        let has_files = !self.files.read(cx).is_empty();
        let has_text = !self.reply.read(cx).text().trim().is_empty();
        let is_ready = (has_files || has_text) && !self.session.read(cx).is_sending;
        div()
            .flex_none()
            .flex()
            .justify_center()
            .border_t_1()
            .border_color(Palette::of(cx).border)
            .child(
                div()
                    .w_full()
                    .max_w(px(COLUMN))
                    .px_6()
                    .py_3()
                    .flex()
                    .flex_wrap()
                    .items_end()
                    .gap_2()
                    .when(has_files, |this| {
                        this.child(div().w_full().child(self.files.clone()))
                    })
                    .child(attach_button(&self.files))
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
                            .disabled(!is_ready)
                            .on_click(cx.listener(|this, _, _, cx| this.send(cx))),
                    ),
            )
    }
}

impl Render for Reader {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let session = self.session.read(cx);
        let Some(selected) = session.selected_message().cloned() else {
            return empty_state(IconName::Mail, t!("mail.choose").into_owned(), cx);
        };
        let thread = session.mail.thread.clone();
        let subject: SharedString = if selected.subject.is_empty() {
            t!("mail.no_subject").into_owned().into()
        } else {
            selected.subject.clone().into()
        };
        let last = thread.len().saturating_sub(1);
        let messages: Vec<_> = thread
            .iter()
            .enumerate()
            .map(|(index, message)| {
                let is_open = index == last || message.id == selected.id;
                if self.unfolded.contains(&message.id) {
                    let unfolded = div().child(self.open_message(index, message, cx));
                    let id = ("unfolded", message.id.0 as u64);
                    enter(unfolded, id, Duration::ZERO, 10.).into_any_element()
                } else if is_open {
                    self.open_message(index, message, cx).into_any_element()
                } else {
                    Self::folded_message(index, message, window, cx)
                }
            })
            .collect();
        let letter = div()
            .w_full()
            .max_w(px(COLUMN))
            .px_6()
            .pt_6()
            .pb_4()
            .child(
                div()
                    .pb_2()
                    .text_size(px(24.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(gpui::relative(1.25))
                    .child(subject),
            )
            .children(messages);
        let content = div()
            .id("letter")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .flex()
            .items_start()
            .justify_center()
            .child(enter(
                letter,
                ("letter", selected.id.0 as u64),
                Duration::ZERO,
                14.,
            ));
        accept_files(div(), &self.files, cx)
            .size_full()
            .flex()
            .flex_col()
            .child(self.toolbar(&selected, cx))
            .children(module_panel(&self.session, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(self.smooth.wrap(content))
                    .children(self.letters.link_target(cx)),
            )
            .child(self.reply_box(cx))
    }
}
