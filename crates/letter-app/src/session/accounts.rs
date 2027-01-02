use gpui::Context;
use letter_accounts::{
    Account, AccountId, MailProvider, Passwords, ProviderDiscovery, Registration, SignIn,
};
use letter_mail::Admitted;

use super::{
    Page, Session,
    notices::Notice,
    refusal::{Refusal, SendingFault, enter_with, told},
};
use crate::app::registrations::registrations;

/// Whether an account is connected now, or the words that say why not. `false`
/// when the user stopped it.
pub type Outcome = Result<bool, Refusal>;

impl Session {
    /// Saves the account only after its server accepted the password. The page
    /// stays, and `finish` gets what went wrong.
    pub fn try_password(
        &mut self,
        account: Account,
        passwords: Passwords,
        cx: &mut Context<Self>,
        finish: impl FnOnce(&mut Self, Outcome, &mut Context<Self>) + 'static,
    ) {
        let secrets = self.services.secrets.clone();
        let work = async move {
            let admitted = enter_with(account, passwords, secrets.as_ref()).await?;
            Ok(Some(admitted))
        };
        self.run(told(work), cx, move |session, accepted, cx| {
            let outcome = session.take_in(accepted, cx);
            finish(session, outcome, cx);
        });
    }

    /// Where somebody goes who just connected a mailbox.
    pub fn show_new_mail(&mut self, cx: &mut Context<Self>) {
        let is_first = self.first_look().is_some();
        self.go_to(if is_first { Page::Now } else { Page::Mail }, cx);
    }

    pub(super) fn take_in(
        &mut self,
        accepted: Option<Result<Option<Admitted>, Refusal>>,
        cx: &mut Context<Self>,
    ) -> Outcome {
        let Some(Admitted { account, sending }) = accepted.transpose()?.flatten() else {
            return Ok(false);
        };
        let id = account.id.clone();
        let fault = SendingFault::of(&account, &sending);
        self.store_account(account, cx)?;
        self.unsigned.remove(&id);
        self.cannot_send.remove(&id);
        if let Some(fault) = fault {
            self.cannot_send.insert(id, fault);
        }
        Ok(true)
    }

    /// Says on its own that a new mailbox cannot send. Where its row or its
    /// page is on screen, that says it.
    pub fn tell_sending_fault(&mut self, id: &AccountId, cx: &mut Context<Self>) {
        if let Some(fault) = self.cannot_send.get(id) {
            self.tell(fault.notice.clone(), cx);
        }
    }

    /// Accounts from another program that nobody signed in to yet. They stand
    /// in the list and count as not read.
    pub fn keep_accounts(&mut self, accounts: Vec<Account>, cx: &mut Context<Self>) {
        for account in accounts {
            if self.account(&account.id).is_some() {
                continue;
            }
            // Its first check comes later, and it is not connected until then.
            self.unsigned.insert(account.id.clone());
            if let Err(refusal) = self.store_account(account, cx) {
                self.notice = Some(Notice::error(&refusal.words));
            }
        }
    }

    /// Keeps the registration that the user made for Letter.
    pub fn register(&mut self, service: SignIn, own: Registration, cx: &mut Context<Self>) {
        self.change_settings(cx, |settings| {
            let sign_in = &mut settings.sign_in;
            match service {
                SignIn::Microsoft => sign_in.microsoft_client_id = own.client_id,
                SignIn::Google => {
                    sign_in.google_client_id = own.client_id;
                    sign_in.google_client_secret = own.client_secret;
                }
                SignIn::Password => {}
            }
        });
        if let Ok(page) = self.services.credentials.page(service) {
            page.register(registrations(service, &self.settings));
        }
    }

    /// Finds out who hosts the mail of an address. Asks nobody in the demo.
    pub fn discover(
        &mut self,
        address: String,
        cx: &mut Context<Self>,
        finish: impl FnOnce(Option<&'static MailProvider>, &mut Context<Self>) + 'static,
    ) {
        if !self.services.is_online {
            return finish(MailProvider::of_address(&address), cx);
        }
        let work = async move { Ok(ProviderDiscovery.find(&address).await) };
        self.run(work, cx, |_, found, cx| finish(found.flatten(), cx));
    }

    /// Saves an account and starts to read it. A known one is replaced and keeps
    /// its place and everything chosen for it.
    fn store_account(&mut self, account: Account, cx: &mut Context<Self>) -> Result<(), Refusal> {
        self.expect_first_look(cx);
        let position = self
            .accounts
            .iter()
            .position(|known| known.id == account.id);
        let account = match position.and_then(|position| self.accounts.get(position)) {
            Some(known) => account.with_choices_of(known),
            None => account,
        };
        let saved = self.services.accounts.save(account);
        let account = saved.map_err(|error| Refusal::of(&error.into()))?;
        self.stop_sync(&account.id);
        match position.and_then(|position| self.accounts.get_mut(position)) {
            Some(known) => *known = account,
            None => self.accounts.push(account),
        }
        self.dismiss_notice(cx);
        self.load_health();
        self.start_sync(cx);
        Ok(())
    }
}
