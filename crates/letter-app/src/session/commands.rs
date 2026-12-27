use gpui::Context;
use letter_mail::{Draft, FolderRole, Message, MessageId};
use letter_spam::Verdict;

use super::{Page, Session};

impl Session {
    /// Messages on screen: the open thread or the open chat.
    pub fn open_messages(&self) -> &[Message] {
        if self.is_messenger() {
            self.open_chat
                .as_ref()
                .map_or(&[], |open| open.messages.as_slice())
        } else {
            &self.thread
        }
    }

    pub fn selected_message(&self) -> Option<&Message> {
        self.thread
            .iter()
            .find(|message| Some(message.id) == self.selected)
            .or(self.thread.last())
    }

    pub(super) fn mark_open_as_seen(&mut self, cx: &mut Context<Self>) {
        let unseen: Vec<MessageId> = self
            .open_messages()
            .iter()
            .filter(|message| !message.state.seen)
            .map(|message| message.id)
            .collect();
        let account = self
            .open_messages()
            .first()
            .map(|open| open.account.clone());
        let account = account.and_then(|id| self.account(&id).cloned());
        let (Some(account), false) = (account, unseen.is_empty()) else {
            return;
        };
        for id in &unseen {
            // The list shows the change now; the server learns in background.
            if let Err(error) = self.services.store.set_seen(*id, true) {
                self.report(error);
            }
        }
        self.reload(cx);
        let gateway = self.services.gateway.clone();
        let work = async move { Ok(gateway.mark_seen(&account, &unseen).await?) };
        self.run(work, cx, |_, _, _| {});
    }

    pub fn toggle_flag(&mut self, id: MessageId, cx: &mut Context<Self>) {
        let Ok(message) = self.services.store.message(id) else {
            return;
        };
        let Some(account) = self.account(&message.account).cloned() else {
            return;
        };
        let gateway = self.services.gateway.clone();
        let flagged = !message.state.flagged;
        if flagged {
            self.learn_wanted(&message);
        }
        let work = async move { Ok(gateway.set_flagged(&account, id, flagged).await?) };
        self.run(work, cx, |session, _, cx| session.reload(cx));
    }

    /// Moves the selected message and opens the next one.
    pub fn move_selected(&mut self, role: FolderRole, cx: &mut Context<Self>) {
        let Some(message) = self.selected_message().cloned() else {
            return;
        };
        if role == FolderRole::Archive {
            self.learn_wanted(&message);
        }
        let next = self
            .messages
            .iter()
            .position(|other| other.id == message.id)
            .and_then(|index| {
                self.messages.get(index + 1).or_else(|| {
                    index
                        .checked_sub(1)
                        .map(|previous| &self.messages[previous])
                })
            })
            .map(|summary| summary.id);
        self.move_message(&message, role, cx, move |session, cx| {
            session.close_conversation();
            session.reload(cx);
            if let Some(next) = next {
                session.open_message(next, cx);
            }
        });
    }

    /// Answering, starring or archiving a message shows that it is wanted.
    /// Few people press "Not spam", and the filter needs both kinds.
    fn learn_wanted(&mut self, message: &Message) {
        if message.outgoing {
            return;
        }
        if let Err(error) = self.services.spam.learn(message, Verdict::Wanted) {
            self.report(error);
        }
    }

    /// Teaches the filter and files the message accordingly.
    pub fn judge_selected(&mut self, verdict: Verdict, cx: &mut Context<Self>) {
        let Some(message) = self.selected_message() else {
            return;
        };
        if let Err(error) = self.services.spam.learn(message, verdict) {
            self.report(error);
        }
        let role = match verdict {
            Verdict::Spam => FolderRole::Spam,
            Verdict::Wanted => FolderRole::Inbox,
        };
        self.move_selected(role, cx);
    }

    pub(super) fn move_message(
        &self,
        message: &Message,
        role: FolderRole,
        cx: &mut Context<Self>,
        finish: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) {
        let Some(account) = self.account(&message.account).cloned() else {
            return;
        };
        let gateway = self.services.gateway.clone();
        let id = message.id;
        let work = async move { Ok(gateway.move_message(&account, id, role).await?) };
        self.run(work, cx, |session, moved, cx| {
            if moved.is_some() {
                finish(session, cx);
            }
        });
    }

    /// Answers the open thread or chat. `sent` runs once the message is out,
    /// so the text is kept if sending fails.
    pub fn reply(
        &mut self,
        body: &str,
        cx: &mut Context<Self>,
        sent: impl FnOnce(&mut Context<Self>) + 'static,
    ) {
        let messages = self.open_messages();
        // Answer the latest letter from others, or continue one's own.
        let parent = messages
            .iter()
            .rfind(|message| !message.outgoing)
            .or(messages.last());
        let (Some(parent), false) = (parent, body.trim().is_empty()) else {
            return;
        };
        let draft = Draft::reply_to(parent, parent.account.as_str(), body.trim());
        let (account, parent) = (parent.account.clone(), parent.clone());
        self.learn_wanted(&parent);
        self.deliver(&account, draft, cx, sent);
    }

    pub fn send_new(
        &mut self,
        draft: Draft,
        cx: &mut Context<Self>,
        sent: impl FnOnce(&mut Context<Self>) + 'static,
    ) {
        if let Some(account) = self.current_account().map(|account| account.id.clone()) {
            self.deliver(&account, draft, cx, sent);
        }
    }

    fn deliver(
        &mut self,
        account: &letter_accounts::AccountId,
        draft: Draft,
        cx: &mut Context<Self>,
        sent: impl FnOnce(&mut Context<Self>) + 'static,
    ) {
        let Some(account) = self.account(account).cloned() else {
            return;
        };
        self.inform("notice.sending", cx);
        let gateway = self.services.gateway.clone();
        let work = async move { Ok(gateway.send(&account, &draft).await?) };
        self.run(work, cx, |session, delivered, cx| {
            if delivered.is_some() {
                session.inform("notice.sent", cx);
                if session.page == Page::Compose {
                    session.page = Page::Mail;
                }
                sent(cx);
                session.reload(cx);
            }
        });
    }
}
