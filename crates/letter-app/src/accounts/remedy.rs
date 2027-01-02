//! What helps a mailbox that is not read or cannot send.

use gpui::{App, Entity, SharedString};
use letter_accounts::Account;
use letter_mail::{AccountState, FailureKind};
use rust_i18n::t;

use crate::{
    session::Session,
    shared::ui::{Button, IconButton, IconName},
};

/// The one thing that helps: a new sign-in, where also the servers can be
/// corrected, or only another try.
pub struct Remedy {
    id: SharedString,
    label: String,
    needs_form: bool,
    session: Entity<Session>,
    account: Account,
}

impl Remedy {
    pub fn of(session: &Entity<Session>, account: &Account, state: &AccountState) -> Self {
        let reason = match state {
            AccountState::NotRead { reason, .. } => Some(*reason),
            _ => None,
        };
        let needs_form = reason
            .is_some_and(|reason| reason.needs_user() || reason == FailureKind::ServerNotFound);
        let label = if reason == Some(FailureKind::NotSignedIn) {
            t!("sign_in.first")
        } else if needs_form {
            t!("sign_in.again")
        } else {
            t!("health.try_again")
        };
        Self::new(session, account, label.into_owned(), needs_form)
    }

    /// For a mailbox that is read and cannot send.
    pub(super) fn sign_in_again(session: &Entity<Session>, account: &Account) -> Self {
        Self::new(session, account, t!("sign_in.again").into_owned(), true)
    }

    fn new(session: &Entity<Session>, account: &Account, label: String, needs_form: bool) -> Self {
        Self {
            id: format!("repair {}", account.address).into(),
            label,
            needs_form,
            session: session.clone(),
            account: account.clone(),
        }
    }

    pub fn button(self) -> Button {
        let (id, label) = (self.id.clone(), self.label.clone());
        let button = Button::new(id, label).small();
        button.on_click(move |_, _, cx| self.help(cx))
    }

    /// Where the words beside it need the room.
    pub fn icon_button(self) -> IconButton {
        let icon = if self.needs_form {
            IconName::Key
        } else {
            IconName::Refresh
        };
        let button = IconButton::new(self.id.clone(), icon, self.label.clone()).outlined();
        button.on_click(move |_, _, cx| self.help(cx))
    }

    fn help(&self, cx: &mut App) {
        // The row below would open the choices of the mailbox.
        cx.stop_propagation();
        self.session.update(cx, |session, cx| {
            if self.needs_form {
                session.repair_account(&self.account, cx);
            } else {
                session.check_account(&self.account.id, cx);
            }
        });
    }
}
