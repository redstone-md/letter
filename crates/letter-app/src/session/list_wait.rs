//! A list from the moment it is asked for until it is on the screen. What was
//! there before stays for a moment, and then no key may act on it: nobody sees
//! it any more.

use gpui::Context;

use super::Session;
use crate::shared::patience::LongWait;

impl Session {
    /// Whether the list that the page names is being read and another one is
    /// still here. After a fault nothing is on its way any more.
    pub fn is_list_coming(&self) -> bool {
        let mail = &self.mail;
        let is_answered = mail.listed.as_ref() == Some(&self.list_key())
            && mail.listed_query == mail.query.trim();
        mail.reloading.is_some() && !is_answered
    }

    /// Whether the rows of another list have left the screen. The results of
    /// one search stay until those of the next are here.
    pub fn are_rows_gone(&self) -> bool {
        let is_long = self.mail.waiting.as_ref().is_some_and(LongWait::is_long);
        if !is_long || !self.is_list_coming() {
            return false;
        }
        let is_empty = match self.is_messenger() {
            true => self.mail.chats.is_empty(),
            false => self.mail.rows.len() == 0,
        };
        is_empty || self.mail.listed.as_ref() != Some(&self.list_key())
    }

    /// Told whenever a reading begins. One that takes the place of another goes
    /// on with its wait.
    pub(super) fn wait_for_list(&mut self, cx: &mut Context<Self>) {
        if !self.is_list_coming() {
            self.mail.waiting = None;
        } else if self.mail.waiting.is_none() {
            self.mail.waiting = Some(LongWait::begin(cx));
        }
    }
}

#[cfg(test)]
impl Session {
    /// As if the store were busy: the answer stays away until the lists are
    /// read again.
    pub(crate) fn hold_lists(&mut self, cx: &mut Context<Self>) {
        self.mail.reloading = Some(cx.spawn(async |_, _| std::future::pending().await));
    }

    pub(crate) fn hold_chat(&mut self, chat: letter_mail::Chat, cx: &mut Context<Self>) {
        self.open_chat(chat.clone(), cx);
        let never = cx.spawn(async |_, _| std::future::pending().await);
        self.mail.opening = Some((chat, never));
    }
}
