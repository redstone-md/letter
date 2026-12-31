//! One mailbox of another program on its way to Letter.

use gpui::{App, Context, Entity, prelude::*};
use letter_accounts::{Account, MailProvider, Passwords, SignIn, typed_password};
use secrecy::{ExposeSecret, SecretString};

use super::import_list::{ImportList, usual_service};
use crate::{
    session::Refusal,
    shared::ui::{TextField, TextFieldEvent},
};

/// A mailbox that another program knows, as it was found there.
pub(super) struct FoundMailbox {
    pub account: Account,
    /// The program it came from, as `scan` named it.
    pub source: &'static str,
    /// The program seems to have saved its password.
    pub has_password: bool,
}

/// A mailbox of another program.
pub(super) struct Candidate {
    pub account: Account,
    pub source: &'static str,
    pub service: SignIn,
    pub is_chosen: bool,
    pub is_checking: bool,
    /// Waits until fewer servers are asked at once.
    pub is_queued: bool,
    /// How often its page in the browser was left without an answer.
    pub times_left: u32,
    /// It was connected from this list and not before.
    pub came_over: bool,
    /// Why the last try did not succeed.
    pub fault: Option<Refusal>,
    pub shows_answer: bool,
    /// Only for those that take one.
    pub password: Option<Entity<TextField>>,
    /// The other program seems to have saved its password.
    pub has_password: bool,
    /// What was read there.
    pub brought: Option<Passwords>,
    /// What its server refused. It is not sent again by itself: some services
    /// lock a mailbox after a few wrong passwords.
    pub refused: Option<SecretString>,
}

impl Candidate {
    pub fn new(found: FoundMailbox, cx: &mut Context<ImportList>) -> Self {
        let service = usual_service(&found.account);
        let id = found.account.id.clone();
        let password = service.is_password().then(|| {
            let field = cx.new(|cx| {
                let field = TextField::new("account.password", cx);
                field.masked()
            });
            cx.subscribe(&field, move |this, _, event, cx| {
                if *event == TextFieldEvent::Submitted {
                    this.connect_one(&id, cx);
                }
                cx.notify();
            })
            .detach();
            field
        });
        Self {
            is_chosen: true,
            is_checking: false,
            is_queued: false,
            times_left: 0,
            came_over: false,
            fault: None,
            shows_answer: false,
            password,
            has_password: found.has_password && service.is_password(),
            brought: None,
            refused: None,
            service,
            source: found.source,
            account: found.account,
        }
    }

    pub fn is_empty(&self, cx: &App) -> bool {
        let field = self.password.as_ref();
        field.is_none_or(|field| field.read(cx).text().trim().is_empty())
    }

    /// The passwords that would be sent now.
    pub fn passwords(&self, cx: &App) -> Option<Passwords> {
        let text = self.password.as_ref()?.read(cx).text();
        if text.trim().is_empty() {
            return None;
        }
        let provider = MailProvider::of_account(&self.account);
        Some(match &self.brought {
            Some(brought) if brought.receiving.expose_secret() == text => brought.clone(),
            Some(brought) => brought.with_receiving(typed_password(text, provider)),
            None => Passwords::same(typed_password(text, provider)),
        })
    }

    /// Whether the field still holds what the server refused.
    pub fn is_spent(&self, cx: &App) -> bool {
        let refused = self.refused.as_ref().zip(self.passwords(cx));
        refused
            .is_some_and(|(refused, now)| refused.expose_secret() == now.receiving.expose_secret())
    }
}
