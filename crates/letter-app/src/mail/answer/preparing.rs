//! What the field knows of the mail it answers.

use std::collections::HashSet;

use gpui::{App, Context};
use letter_attention::{CaseId, MessageKey};
use letter_mail::MessageId;

use super::{Answer, Place};
use crate::{
    mail::writing::{Editor, Reason},
    session::writing::{Letter, Prepared, Waiting},
};

impl Answer {
    pub(super) fn open_case(&self, of: &MessageKey, cx: &App) -> Option<CaseId> {
        let case = self.session.read(cx).attention.case_of(of);
        case.map(|case| case.id)
    }

    /// The pictures of these mails are on screen, so they may travel along.
    pub fn show_pictures_of(&mut self, mails: &HashSet<MessageId>, cx: &mut Context<Self>) {
        if self.pictures == *mails {
            return;
        }
        let is_parent = |shown: &HashSet<MessageId>, id| shown.contains(&id);
        let parent = self.parent(cx).map(|(_, id)| id);
        let has_changed =
            parent.is_some_and(|id| is_parent(&self.pictures, id) != is_parent(mails, id));
        self.pictures.clone_from(mails);
        if has_changed && self.place == Place::Reader && self.is_empty(cx) {
            self.prepare(cx);
        }
    }

    pub(super) fn prepare(&mut self, cx: &mut Context<Self>) {
        let Some((key, id)) = self.parent(cx) else {
            return;
        };
        self.case = self.open_case(&key, cx);
        let with_pictures = self.pictures.contains(&id);
        let (this, conversation) = (cx.entity().downgrade(), self.conversation.clone());
        self.session.update(cx, |session, cx| {
            session.begin_answer(key, with_pictures, cx, move |prepared, cx| {
                this.update(cx, |this, cx| {
                    if this.conversation == conversation {
                        this.take_prepared(prepared, cx);
                    }
                })
                .ok();
            });
        });
    }

    fn take_prepared(&mut self, prepared: Prepared, cx: &mut Context<Self>) {
        let reason = Reason::of_answer(prepared.around.written_to.clone());
        self.tools
            .sender
            .update(cx, |sender, cx| sender.explain(reason, cx));
        let (case, answers) = (prepared.case, prepared.answers.clone());
        self.tools.after.update(cx, |after, cx| {
            after.concern(case, Some(Waiting::Mail(answers)), cx);
        });
        let around = prepared.around.clone();
        self.tools
            .review
            .update(cx, |review, _| review.around = around);
        if self.base.is_none() || self.is_empty(cx) {
            self.base = Some(self.begun_with(&prepared, cx));
            self.show_signature(cx);
        }
        self.prepared = Some(prepared);
        if !self.is_empty(cx) {
            // It was typed before anybody knew to whom.
            self.keep(cx);
        }
        cx.notify();
    }

    fn begun_with(&self, prepared: &Prepared, cx: &mut Context<Self>) -> Letter {
        let mut draft = prepared.draft(self.to).clone();
        let quote = prepared.quote.as_ref();
        let quote = quote.filter(|_| self.place == Place::Reader);
        draft.original = quote.map(|quote| quote.original.clone());
        if !self.session.read(cx).settings.writing.signs_answers || self.place == Place::Chat {
            draft.signature = Some(String::new());
        }
        let pictures = quote.map(|quote| quote.pictures.clone());
        self.tools
            .files
            .update(cx, |tray, _| tray.pass_on(pictures.unwrap_or_default()));
        Letter {
            account: prepared.account.clone(),
            answers: Some(prepared.answers.clone()),
            draft,
            files: Vec::new(),
            follow_up: None,
            plan: None,
        }
    }
}
