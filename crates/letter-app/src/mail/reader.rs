use std::collections::HashSet;

use gpui::{
    Context, Entity, Focusable as _, ScrollHandle, SharedString, Window, div, prelude::*, px,
};
use letter_mail::MessageId;
use rust_i18n::t;

use super::{AttachmentTray, accept_files, attach_button, letters::Letters, module_panel};
use crate::{
    session::{ModuleOutput, Session},
    shared::{
        keys::shortcut,
        palette::Palette,
        ui::{
            Button, IconName, SmoothScroll, TextField, TextFieldEvent, TypeScale, dp, empty_state,
        },
    },
};

/// Longer lines are tiring to read. In units of the text size, see `dp`.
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

    /// Lets the user write an answer to the open mail.
    pub fn focus_reply(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.reply.focus_handle(cx), cx);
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
                    .max_w(dp(COLUMN))
                    .px(dp(24.))
                    .py(dp(12.))
                    .flex()
                    .flex_wrap()
                    .items_end()
                    .gap(dp(8.))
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
                            .key(shortcut("↵"))
                            .primary()
                            .disabled(!is_ready)
                            .on_click(cx.listener(|this, _, _, cx| this.send(cx))),
                    ),
            )
    }
}

impl Render for Reader {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
                if is_open || self.unfolded.contains(&message.id) {
                    self.open_message(index, message, cx).into_any_element()
                } else {
                    Self::folded_message(index, message, cx)
                }
            })
            .collect();
        let letter = div()
            .w_full()
            .max_w(dp(COLUMN))
            .px(dp(24.))
            .pt(dp(24.))
            .pb(dp(16.))
            .child(div().pb(dp(8.)).type_title().child(subject))
            .children(messages);
        let content = div()
            .id("letter")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .flex()
            .items_start()
            .justify_center()
            .child(letter);
        accept_files(div(), &self.files, cx)
            .size_full()
            .flex()
            .flex_col()
            .type_body()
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
