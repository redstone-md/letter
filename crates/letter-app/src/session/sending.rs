//! Mail on its way out, and what becomes of the case it answers.

use std::path::PathBuf;

use gpui::Context;
use letter_accounts::AccountId;
use letter_attention::{CaseDraft, ReturnItem};
use letter_mail::{Draft, Message};
use letter_spam::Verdict;
use rust_i18n::t;

use super::{Sending, Session, attachments::read_files, attention::PATIENCE};
use crate::{
    app::triage::{Command, Errand, Wait},
    shared::calendar::in_working_days,
};

/// What happens to an open case when its answer is out (section 5.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterSending {
    Close,
    /// Away until they answer, for some working days at most.
    Wait,
    /// It stays on Now.
    Keep,
}

impl AfterSending {
    /// What is offered for a case, the usual one first. One with a date or a
    /// loss is never put away by an answer alone.
    pub fn choices(case: &CaseDraft) -> [Self; 2] {
        if case.is_settled_by_mail() {
            [Self::Close, Self::Wait]
        } else {
            [Self::Keep, Self::Close]
        }
    }
}

impl Session {
    /// Whether an answer to the open thread is on its way.
    pub fn is_answering(&self) -> bool {
        let open = self.open_messages().first().map(|open| &open.thread_key);
        matches!(&self.sending, Some(Sending::Answer(thread)) if Some(thread) == open)
    }

    /// Answering a message shows that it is wanted. Few people press
    /// "Not spam", and the filter needs both kinds.
    fn learn_wanted(&mut self, message: &Message) {
        if message.outgoing {
            return;
        }
        if let Err(error) = self.services.spam.learn(message, Verdict::Wanted) {
            self.report(error);
        }
    }

    /// Answers the open thread or chat. `sent` runs once the message is out,
    /// so the text is kept if sending fails.
    pub fn reply(
        &mut self,
        body: &str,
        files: Vec<PathBuf>,
        after: AfterSending,
        cx: &mut Context<Self>,
        sent: impl FnOnce(&mut Context<Self>) + 'static,
    ) {
        let messages = self.open_messages();
        // Answer the latest letter from others, or continue one's own.
        let parent = messages
            .iter()
            .rfind(|message| !message.outgoing)
            .or(messages.last());
        let (Some(parent), false) = (parent, body.trim().is_empty() && files.is_empty()) else {
            return;
        };
        let draft = Draft::reply_to(parent, parent.account.as_str(), body.trim());
        let parent = parent.clone();
        self.learn_wanted(&parent);
        // What stands on the card now: another mail may be open by then.
        let case = self.shown_item();
        self.deliver(
            &parent.account,
            draft,
            files,
            Sending::Answer(parent.thread_key),
            cx,
            move |session, cx| {
                sent(cx);
                if let Some(case) = case {
                    session.follow_answer(case, after, cx);
                }
            },
        );
    }

    /// Settles the case that was answered, as the line above the answer said.
    fn follow_answer(&mut self, case: ReturnItem, after: AfterSending, cx: &mut Context<Self>) {
        if self.open_case(&case).is_none() {
            return;
        }
        match after {
            AfterSending::Keep => {}
            AfterSending::Close => self.decide(case, Command::Done, cx),
            AfterSending::Wait => {
                let wait = Wait {
                    until: in_working_days(PATIENCE),
                    until_answer: true,
                    note: String::new(),
                };
                self.decide(case, Command::Later(wait), cx);
            }
        }
    }

    /// Sends a new message from an account.
    pub fn send_new(
        &mut self,
        account: &AccountId,
        draft: Draft,
        files: Vec<PathBuf>,
        cx: &mut Context<Self>,
        sent: impl FnOnce(&mut Session, &mut Context<Self>) + 'static,
    ) {
        self.deliver(account, draft, files, Sending::NewMail, cx, sent);
    }

    fn deliver(
        &mut self,
        account: &AccountId,
        mut draft: Draft,
        files: Vec<PathBuf>,
        what: Sending,
        cx: &mut Context<Self>,
        sent: impl FnOnce(&mut Session, &mut Context<Self>) + 'static,
    ) {
        let Some(account) = self.account(account).cloned() else {
            return;
        };
        if self.sending.is_some() {
            return;
        }
        self.sending = Some(what);
        self.inform(t!("notice.sending"), cx);
        let gateway = self.services.gateway.clone();
        let id = account.id.clone();
        let work = async move {
            draft.files = tokio::task::spawn_blocking(move || read_files(&files)).await??;
            Ok(gateway.send(&account, &draft).await?)
        };
        self.run(work, cx, move |session, delivered, cx| {
            session.sending = None;
            if delivered.is_some() {
                session.inform(t!("notice.sent"), cx);
                sent(session, cx);
                session.reload(cx);
                session.send_for(Errand::CatchUp);
                // Some servers file the sent message themselves.
                session.synchronize_account(&id);
            }
        });
    }
}
