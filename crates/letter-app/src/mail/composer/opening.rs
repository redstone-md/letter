//! Which letter is in the sheet, and where it goes when the sheet is left.

use gpui::{App, Context, Entity, Focusable, Window};
use letter_mail::{Draft, SentCopies};
use rust_i18n::t;

use super::Composer;
use crate::{
    mail::writing::{Editor, Reason, Review},
    session::{
        Page, Session,
        writing::{FollowUp, Letter, Prepared, Slot, Waiting},
    },
};

impl Composer {
    pub fn focus_first(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle(cx), cx);
    }

    /// Closing the sheet keeps the letter among the drafts, and the next one is
    /// another letter.
    pub(super) fn follow_session(
        &mut self,
        session: Entity<Session>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_open = session.read(cx).page == Page::Compose;
        let was_open = std::mem::replace(&mut self.is_open, is_open);
        let writing = &session.read(cx).writing;
        let wants_other = writing.to_open.is_some() || writing.to_go_on.is_some();
        if was_open && (!is_open || wants_other) {
            self.leave(cx);
        }
        if let Some(draft) = session.update(cx, |session, _| session.writing.to_open.take()) {
            let id = draft.id;
            let chosen = session.update(cx, |session, _| {
                session.writing.in_composer = Some(id);
                (session.writing.wish.take(), session.writing.plan.take())
            });
            let mut letter = Letter::from_stored(draft);
            (letter.follow_up, letter.plan) = chosen;
            let slot = Slot::of(id, letter.files.clone());
            let is_begun = session.update(cx, |session, _| session.writing.begun.take());
            self.go_on(letter.clone(), slot.clone(), window, cx);
            if is_begun == Some(id) {
                self.tools
                    .keeper
                    .update(cx, |keeper, _| keeper.begin(letter, slot));
            }
            if session.read(cx).writing.may_have_arrived(id) {
                self.tools.review.update(cx, Review::doubt);
            }
        } else if let Some((letter, slot)) =
            session.update(cx, |session, _| session.writing.to_go_on.take())
        {
            session.update(cx, |session, _| session.writing.in_composer = slot.id());
            self.go_on(letter, slot, window, cx);
            self.keep(cx);
        } else if is_open && !was_open {
            self.show(None, cx);
        }
        cx.notify();
    }

    fn go_on(&mut self, letter: Letter, slot: Slot, window: &mut Window, cx: &mut Context<Self>) {
        self.tools
            .keeper
            .update(cx, |keeper, _| keeper.go_on(letter.clone(), slot));
        self.show(Some(letter), cx);
        self.focus_first(window, cx);
    }

    fn leave(&mut self, cx: &mut Context<Self>) {
        let words = match self.tools.plan {
            Some(_) => t!("drafts.kept_unplanned"),
            None => t!("drafts.kept"),
        };
        let words = words.into_owned();
        self.tools
            .keeper
            .update(cx, |keeper, cx| keeper.leave(Some(words), cx));
        self.session.update(cx, |session, cx| {
            session.writing.in_composer = None;
            cx.notify();
        });
        self.show(None, cx);
    }

    pub(super) fn show(&mut self, letter: Option<Letter>, cx: &mut Context<Self>) {
        self.tools.turn += 1;
        let draft = letter.as_ref().map(|letter| letter.draft.clone());
        let draft = draft.unwrap_or_default();
        let files = letter.as_ref().map(|letter| letter.files.clone());
        let from = letter
            .as_ref()
            .and_then(|letter| self.sender_of(letter, cx));
        let wish = letter
            .as_ref()
            .and_then(|letter| letter.follow_up.as_deref());
        let wish = wish.and_then(FollowUp::read);
        self.tools
            .sender
            .update(cx, |sender, cx| sender.reset(from, cx));
        self.tools
            .after
            .update(cx, |after, cx| after.reset(wish, cx));
        self.tools.review.update(cx, |review, cx| review.reset(cx));
        self.tools.shows_original = false;
        self.tools
            .plan_for(letter.as_ref().and_then(|letter| letter.plan), cx);
        self.has_copies = false;
        self.signature.clear(cx);
        let (subject, body) = (draft.subject.clone(), draft.body.clone());
        let signature = draft.signature.clone();
        let answers = letter.as_ref().and_then(|letter| letter.answers.clone());
        self.base = letter;
        self.show_people(draft, cx);
        self.follow_sender(cx);
        if let Some(own) = signature {
            self.signature.write(&own, cx);
        }
        self.subject.update(cx, |field, cx| {
            field.set_text(&subject, cx);
            field.place_cursor(0);
        });
        self.body.update(cx, |field, cx| field.set_text(&body, cx));
        self.tools
            .files
            .update(cx, |tray, cx| tray.fill(files.unwrap_or_default(), cx));
        if let Some(key) = answers {
            let this = cx.entity().downgrade();
            self.session.update(cx, |session, cx| {
                session.begin_answer(key, false, cx, move |prepared, cx| {
                    this.update(cx, |this, cx| this.look_around(prepared, cx))
                        .ok();
                });
            });
        }
    }

    /// What is known of the mail that is answered.
    fn look_around(&mut self, prepared: Prepared, cx: &mut Context<Self>) {
        let answers = self
            .base
            .as_ref()
            .and_then(|letter| letter.answers.as_ref());
        if answers != Some(&prepared.answers) {
            return;
        }
        let reason = Reason::of_answer(prepared.around.written_to.clone());
        self.tools
            .sender
            .update(cx, |sender, cx| sender.explain(reason, cx));
        self.tools.after.update(cx, |after, cx| {
            after.concern(prepared.case, Some(Waiting::Mail(prepared.answers)), cx);
        });
        self.tools
            .review
            .update(cx, |review, _| review.around = prepared.around);
        self.keep(cx);
    }

    pub(super) fn show_people(&mut self, draft: Draft, cx: &mut Context<Self>) {
        self.has_copies |= !draft.cc.is_empty() || !draft.bcc.is_empty();
        let fields = [
            (&self.to, draft.to),
            (&self.cc, draft.cc),
            (&self.bcc, draft.bcc),
        ];
        for (field, people) in fields {
            field.update(cx, |field, cx| field.show(people, cx));
        }
    }

    /// The first recipient may decide the address, and the address decides the
    /// signature and whom the address book names first.
    pub(super) fn follow_sender(&mut self, cx: &mut Context<Self>) {
        let first = self.to.read(cx).people(cx);
        let first = first.first().map(|person| person.email.clone());
        self.tools
            .sender
            .update(cx, |sender, cx| sender.follow_recipient(first, cx));
        let sender = self.tools.sender.read(cx).address(cx);
        let session = self.session.read(cx);
        let signature = session.signature_of(&sender);
        let account = session.account_with(&sender);
        let account = account.and_then(|id| session.account(&id));
        let copies = account.map(SentCopies::of);
        let account = account.map(|account| account.id.clone());
        for field in [&self.to, &self.cc, &self.bcc] {
            field.update(cx, |field, _| field.set_account(account.clone()));
        }
        // Another provider names its copy anew, and nobody could find it.
        let is_new = self
            .base
            .as_ref()
            .is_none_or(|letter| letter.answers.is_none());
        if is_new {
            let waiting = (copies == Some(SentCopies::ByLetter)).then_some(Waiting::Letter);
            self.tools
                .after
                .update(cx, |after, cx| after.concern(None, waiting, cx));
        }
        self.signature.follow(signature, cx);
    }

    /// The address that a stored letter leaves from.
    fn sender_of(&self, letter: &Letter, cx: &App) -> Option<String> {
        let chosen = letter.draft.from.as_ref().map(|from| from.email.clone());
        let session = self.session.read(cx);
        let main = || Some(session.account(&letter.account)?.address.clone());
        chosen.or_else(main)
    }
}
