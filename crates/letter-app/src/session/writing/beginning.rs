//! New letters whose head is filled in already.

use chrono::Utc;
use gpui::Context;
use letter_mail::Draft;

use crate::session::{Page, Session};

impl Session {
    /// Opens a letter that a `mailto:` link asks for. Nothing is sent before
    /// the user has seen it.
    pub fn write_from_link(&mut self, link: &str, cx: &mut Context<Self>) {
        match Draft::from_link(link) {
            Some(draft) => self.begin_letter(draft, cx),
            None => tracing::warn!("another program gave a link that is no letter"),
        }
    }

    /// Opens a letter in the composer, from the address last used with its
    /// first recipient.
    pub fn begin_letter(&mut self, draft: Draft, cx: &mut Context<Self>) {
        let first = draft.recipients().next();
        let sender = self.sender_for(first.map(|person| person.email.as_str()));
        let account = self.account_with(&sender);
        let Some(account) = account.and_then(|id| self.account(&id)) else {
            return self.show(Page::AddAccount, cx);
        };
        let from = self.identity(account, &sender);
        let account = account.id.clone();
        let draft = Draft { from, ..draft };
        self.write_down(
            move |dispatch| {
                let drafts = &dispatch.drafts;
                Ok(drafts.create(Utc::now(), &account, None, &draft)?)
            },
            cx,
            |session, draft, cx| {
                if let Some(draft) = draft {
                    session.open_draft(draft, cx);
                }
            },
        );
    }
}
