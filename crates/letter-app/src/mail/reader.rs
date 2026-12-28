use std::collections::HashSet;

use gpui::{
    Context, Entity, FocusHandle, Focusable, Pixels, ScrollHandle, Task, Window, div, prelude::*,
    px,
};
use letter_mail::MessageId;
use rust_i18n::t;

use super::{
    Answer, AttachmentTray, attach_button,
    case_card::{CaseCard, Line},
    dossier::Dossier,
    letters::Letters,
    link_card::LinkCard,
    link_row::KnownLink,
    message_menu::MessageMenu,
    opening::Reading,
    wire::Wire,
};
use crate::{
    session::{Session, writing::AfterSending},
    shared::{
        keys::shortcut,
        palette::Palette,
        ui::{Button, IconName, SmoothScroll, TextField, dp},
    },
};

/// Longer lines are tiring to read. In units of the text size, see `dp`.
pub(super) const COLUMN: f32 = 860.;

/// Below this width a written button would take the room of the answer.
const NARROW: f32 = 640.;

/// The open thread with a reply field below it.
pub struct Reader {
    pub(super) session: Entity<Session>,
    reply: Entity<TextField>,
    /// What the user chose to happen to the case once it is answered.
    pub(super) after: Option<AfterSending>,
    pub(super) files: Entity<AttachmentTray>,
    answer: Entity<Answer>,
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
    pub(super) menu: Option<MessageMenu>,
    /// Nothing to see: Tab goes on from here into the text.
    pub(super) beginning: FocusHandle,
    pub(super) wire: Wire,
    /// Measured in the last frame.
    pub(super) width: Option<Pixels>,
    pub(super) scroll: ScrollHandle,
    pub smooth: SmoothScroll,
}

impl Reader {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, Self::follow_session).detach();
        let reply = cx.new(|cx| TextField::new(t!("mail.reply_placeholder"), cx).multiline(false));
        let files = cx.new(|_| AttachmentTray::new(session.clone()));
        let answer = cx.new(|cx| Answer::new(session.clone(), reply.clone(), files.clone(), cx));
        cx.observe(&answer, |_, _, cx| cx.notify()).detach();
        let scroll = ScrollHandle::new();
        Self {
            session,
            files,
            reply,
            after: None,
            answer,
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
            menu: None,
            beginning: cx.focus_handle(),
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
            self.after = None;
            self.unfolded.clear();
            self.unfolded_passages.clear();
            self.card = CaseCard::default();
            self.link_card = None;
            self.menu = None;
            self.letters = Letters::default();
            self.smooth.stop();
            self.scroll.set_offset(gpui::Point::default());
        }
        // Under the messenger an answer belongs to the open chat.
        let state = session.read(cx);
        let is_here = !state.is_messenger() && state.mail.is_reading;
        let thread = self.thread_key.clone().filter(|_| is_here);
        self.answer
            .update(cx, |answer, cx| answer.follow(thread, cx));
        self.follow_dossier(cx);
        self.settle_case_end(cx);
        cx.notify();
    }

    /// Tells the answer what shall become of the case once it is out.
    pub(super) fn settle_case_end(&self, cx: &mut Context<Self>) {
        let end = self.case_end();
        self.answer.update(cx, |answer, _| answer.end = end);
    }

    /// Lets the user write an answer to the open mail.
    pub fn focus_reply(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.reply.focus_handle(cx), cx);
    }

    pub(super) fn reply_box(&self, cx: &mut Context<Self>) -> gpui::Div {
        let has_files = !self.files.read(cx).is_empty();
        let has_text = !self.reply.read(cx).text().trim().is_empty();
        let is_ready = self.answer.read(cx).is_ready(cx);
        let answer = self.answer.clone();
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
                    .when(has_files || has_text, |this| {
                        this.children(self.after_line(cx))
                    })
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
                            .when(is_narrow, Button::icon_only)
                            .key(shortcut("↵"))
                            .primary()
                            .disabled(!is_ready)
                            .on_click(move |_, _, cx| answer.update(cx, Answer::send)),
                    ),
            )
    }
}
