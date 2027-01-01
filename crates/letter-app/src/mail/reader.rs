use std::collections::{HashMap, HashSet};

use gpui::{Context, Entity, FocusHandle, Pixels, ScrollHandle, SharedString, Task, prelude::*};
use letter_mail::MessageId;

use super::{
    answer::{self, Answer},
    arriving::{AnswerRoom, WantedAnswer},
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
    session::Session,
    shared::{
        patience::{Patience, Sign},
        ui::SmoothScroll,
    },
};

/// Longer lines are tiring to read. In units of the text size, see `dp`.
pub(super) const COLUMN: f32 = 860.;

/// The open thread with a reply field below it.
pub struct Reader {
    pub(super) session: Entity<Session>,
    pub(super) answer: Entity<Answer>,
    /// Thread the reply text belongs to.
    pub(super) thread_key: Option<String>,
    /// Earlier messages the user asked to see.
    pub(super) unfolded: HashSet<MessageId>,
    /// Folded parts of a text the user asked to see.
    pub(super) unfolded_passages: HashSet<(MessageId, usize)>,
    pub(super) letters: Letters,
    /// The first line of folded messages, and the reading they come from.
    pub(super) previews: HashMap<MessageId, SharedString>,
    previews_of: u64,
    /// The mail that is on its way, as the session said it last.
    pub(super) arriving: Option<MessageId>,
    /// An answer that was asked for before its mail is here.
    pub(super) wanted: Option<WantedAnswer>,
    /// How long the text of the open mail is waited for, from the click on.
    pub(super) patience: Patience,
    pub(super) sign: Sign,
    pub(super) answer_room: AnswerRoom,
    /// What is known of the thread. `None` for a moment after it was opened.
    pub(super) dossier: Option<Dossier>,
    pub(super) dossier_of: Option<Reading>,
    pub(super) reading: Task<()>,
    pub(super) links: Vec<KnownLink>,
    pub(super) looking_up: Task<()>,
    /// The values of the case, as they are on screen.
    pub(super) lines: Vec<Line>,
    /// A card stood beside this thread.
    pub(super) keeps_column: bool,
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
    /// Of the column beside the letter.
    pub(super) beside: (ScrollHandle, SmoothScroll),
}

impl Reader {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, Self::follow_session).detach();
        let answer = cx.new(|cx| Answer::new(session.clone(), answer::Place::Reader, cx));
        cx.observe(&answer, |_, _, cx| cx.notify()).detach();
        let scroll = ScrollHandle::new();
        Self {
            session,
            answer,
            thread_key: None,
            unfolded: HashSet::new(),
            unfolded_passages: HashSet::new(),
            letters: Letters::default(),
            previews: HashMap::new(),
            previews_of: 0,
            arriving: None,
            wanted: None,
            patience: Patience::default().replaced(),
            sign: Sign::None,
            answer_room: AnswerRoom::default(),
            dossier: None,
            dossier_of: None,
            reading: Task::ready(()),
            links: Vec::new(),
            looking_up: Task::ready(()),
            lines: Vec::new(),
            keeps_column: false,
            card: CaseCard::default(),
            link_card: None,
            menu: None,
            beginning: cx.focus_handle(),
            wire: Wire::default(),
            width: None,
            smooth: SmoothScroll::new(&scroll),
            beside: {
                let scroll = ScrollHandle::new();
                let smooth = SmoothScroll::new(&scroll);
                (scroll, smooth)
            },
            scroll,
        }
    }

    fn follow_session(&mut self, session: Entity<Session>, cx: &mut Context<Self>) {
        if self.follow_arrival(cx) {
            return;
        }
        let readings = session.read(cx).mail.readings;
        if self.previews_of != readings {
            self.previews_of = readings;
            self.previews.clear();
        }
        let key = session
            .read(cx)
            .mail
            .thread
            .first()
            .map(|message| message.thread_key.clone());
        if key != self.thread_key {
            self.thread_key = key;
            self.unfolded.clear();
            self.previews.clear();
            self.keeps_column = false;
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
        let with_pictures = &self.letters.loading;
        self.answer.update(cx, |answer, cx| {
            answer.show_pictures_of(with_pictures, cx);
            answer.follow(thread, cx);
        });
        self.follow_translations(cx);
        self.follow_dossier(cx);
        cx.notify();
    }
}
