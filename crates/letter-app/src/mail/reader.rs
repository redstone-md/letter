use std::collections::HashSet;

use gpui::{Context, Entity, Focusable, Pixels, ScrollHandle, Task, Window, div, prelude::*, px};
use letter_attention::{CaseState, ReturnItem};
use letter_core::Place;
use letter_mail::MessageId;
use rust_i18n::t;

use super::{
    AttachmentTray, attach_button,
    case_card::{CaseCard, Line},
    dossier::Dossier,
    letters::Letters,
    link_card::LinkCard,
    link_row::KnownLink,
    opening::Reading,
    wire::Wire,
};
use crate::{
    session::{ModuleOutput, Session},
    shared::{
        keys::shortcut,
        palette::Palette,
        ui::{Button, IconName, SmoothScroll, TextField, TextFieldEvent, dp},
    },
};

/// Longer lines are tiring to read. In units of the text size, see `dp`.
pub(super) const COLUMN: f32 = 860.;

/// The open thread with a reply field below it.
pub struct Reader {
    pub(super) session: Entity<Session>,
    reply: Entity<TextField>,
    pub(super) files: Entity<AttachmentTray>,
    /// Thread the reply text belongs to.
    thread_key: Option<String>,
    /// Earlier messages the user asked to see.
    pub(super) unfolded: HashSet<MessageId>,
    /// Folded parts of a text the user asked to see.
    pub(super) unfolded_passages: HashSet<(MessageId, usize)>,
    pub(super) letters: Letters,
    /// What is known of the thread. `None` for a moment after it was opened.
    pub(super) dossier: Option<Dossier>,
    pub(super) dossier_of: Option<Reading>,
    pub(super) reading: Task<()>,
    pub(super) links: Vec<KnownLink>,
    pub(super) looking_up: Task<()>,
    /// The values of the case, as they are on screen.
    pub(super) lines: Vec<Line>,
    pub(super) card: CaseCard,
    pub(super) link_card: Option<LinkCard>,
    pub(super) wire: Wire,
    /// Measured in the last frame.
    pub(super) width: Option<Pixels>,
    pub(super) scroll: ScrollHandle,
    pub(super) smooth: SmoothScroll,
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
            unfolded_passages: HashSet::new(),
            letters: Letters::default(),
            dossier: None,
            dossier_of: None,
            reading: Task::ready(()),
            links: Vec::new(),
            looking_up: Task::ready(()),
            lines: Vec::new(),
            card: CaseCard::default(),
            link_card: None,
            wire: Wire::default(),
            width: None,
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
            self.unfolded_passages.clear();
            self.card = CaseCard::default();
            self.link_card = None;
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
        self.follow_dossier(cx);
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

    /// What "Done" settles here: the case, or a mail that is not sorted out.
    pub(super) fn open_item(&self, cx: &gpui::App) -> Option<ReturnItem> {
        let session = self.session.read(cx);
        let case = self
            .dossier
            .as_ref()
            .and_then(|dossier| dossier.case.as_ref());
        if let Some(file) = case.filter(|file| file.case.state != CaseState::Done) {
            return Some(file.item());
        }
        let message = session.selected_message()?;
        // Mail of a settled case is placed anew in a moment.
        let is_settled = case.is_some_and(|file| file.case.messages.contains(&message.key));
        let is_waiting = match message.place {
            Place::Unclear => true,
            Place::NeedsMe => !is_settled,
            _ => false,
        };
        is_waiting.then(|| ReturnItem::Mail(message.key.clone()))
    }

    pub(super) fn reply_box(&self, cx: &mut Context<Self>) -> gpui::Div {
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
