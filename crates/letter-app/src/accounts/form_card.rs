//! The same form as a card beside the steps of a service, for the setting up.

use gpui::{
    App, AppContext as _, Bounds, Context, Entity, EventEmitter, Focusable, Pixels, Window,
};
use letter_accounts::{Account, AccountId, MailProvider, Passwords, SignIn};

use super::{AccountForm, provider_choice::ProviderChoice};
use crate::{app::registrations::registration, session::Refusal, shared::ui::TextField};

/// A mailbox was connected.
pub struct Joined(pub AccountId);

impl EventEmitter<Joined> for AccountForm {}

/// What the steps beside the card have to know.
pub struct Standing<'a> {
    pub is_checking: bool,
    pub refusal: Option<&'a Refusal>,
    /// So many passwords were refused one after another.
    pub refusals: u8,
    /// Who keeps the mailbox, as far as that is known.
    pub provider: Option<&'static MailProvider>,
}

impl AccountForm {
    /// Empties the form for a service. The name is that of the mailbox before.
    pub fn begin(&mut self, choice: ProviderChoice, address: &str, cx: &mut Context<Self>) {
        self.clear(cx);
        self.start_anew(choice, cx);
        let name = {
            let mut accounts = self.session.read(cx).accounts.iter().rev();
            let known = accounts.find(|account| !account.name.is_empty());
            known
                .map(|account| account.name.clone())
                .unwrap_or_default()
        };
        if name.is_empty() {
            self.ask_the_system(cx);
        }
        self.name.update(cx, |field, cx| field.set_text(&name, cx));
        self.address.update(cx, |field, cx| {
            field.set_text(address, cx);
            field.place_cursor(address.find('@').unwrap_or(address.len()));
        });
    }

    /// The computer often knows how its user is called.
    fn ask_the_system(&self, cx: &mut Context<Self>) {
        let asking = cx.background_spawn(async { whoami::realname().unwrap_or_default() });
        let field = self.name.downgrade();
        cx.spawn(async move |_, cx| {
            let name = asking.await;
            field
                .update(cx, |field, cx| {
                    // One word is the name of a login, not of a person.
                    if field.text().is_empty() && name.trim().contains(' ') {
                        field.set_text(name.trim(), cx);
                    }
                })
                .ok();
        })
        .detach();
    }

    /// A mailbox of another program, for which only the password is missing.
    pub fn begin_with(
        &mut self,
        account: &Account,
        brought: Option<&Passwords>,
        cx: &mut Context<Self>,
    ) {
        self.start_anew(ProviderChoice::of_address(&account.address), cx);
        self.fill(account, cx);
        self.bring(brought, cx);
        // The servers matter only when they are the fault.
        self.shows_servers = self.session.read(cx).cannot_send.contains_key(&account.id);
        self.choice = Some(SignIn::Password);
    }

    fn start_anew(&mut self, choice: ProviderChoice, cx: &mut Context<Self>) {
        self.leave_try(cx);
        self.renewed = None;
        self.shows_servers = false;
        self.refusals = 0;
        self.provider = Some(choice);
        // The way through the browser is offered above the steps.
        self.choice = Some(SignIn::Password);
        self.password.update(cx, |field, cx| {
            field.set_text("", cx);
            field.set_masked(true, cx);
        });
    }

    /// The card draws the frames around its fields by itself.
    pub fn set_card(&mut self, is_card: bool, cx: &mut Context<Self>) {
        if self.is_card == is_card {
            return;
        }
        self.is_card = is_card;
        for field in [&self.name, &self.address, &self.password, &self.login] {
            field.update(cx, |field, _| field.set_framed(!is_card));
        }
        if !is_card {
            self.password
                .update(cx, |field, cx| field.set_masked(true, cx));
        }
        cx.notify();
    }

    pub fn standing(&self, cx: &App) -> Standing<'_> {
        Standing {
            is_checking: self.is_checking,
            refusal: self.refusal.as_ref(),
            refusals: self.refusals,
            provider: self.provider(cx),
        }
    }

    /// The server that is asked for mail.
    pub fn host(&self, cx: &App) -> String {
        self.servers_to_ask(cx).0.host
    }

    /// The main button of the card.
    pub fn submit(&mut self, cx: &mut Context<Self>) {
        let is_filled = !self.service(cx).is_password() || self.is_filled(cx);
        if is_filled && self.session.read(cx).services.is_online {
            self.connect(cx);
        }
    }

    pub fn chosen(&self) -> Option<ProviderChoice> {
        self.provider
    }

    pub fn is_filled(&self, cx: &App) -> bool {
        let has_text = |field: &Entity<TextField>| !field.read(cx).text().trim().is_empty();
        has_text(&self.address) && has_text(&self.password)
    }

    /// Back to the steps, with everything typed still in the fields.
    pub fn forget_refusal(&mut self, cx: &mut Context<Self>) {
        self.refusal = None;
        cx.notify();
    }

    /// Puts the keyboard where the next thing is to be typed. After a refusal
    /// the password is selected, so that a new one takes its place.
    pub fn focus_first(&self, window: &mut Window, cx: &mut Context<Self>) {
        let has_name = {
            let address = self.address.read(cx).text().trim();
            address.contains('@') && !address.starts_with('@')
        };
        // Google asks for the password itself.
        let has_name = has_name && !self.has_one_way(cx);
        let field = if has_name {
            &self.password
        } else {
            &self.address
        };
        window.focus(&field.focus_handle(cx), cx);
        if has_name {
            self.password
                .update(cx, |field, cx| field.select_everything(window, cx));
        }
    }

    /// Where the field stands that has the keyboard.
    pub fn focused_field(&self, window: &Window, cx: &App) -> Option<Bounds<Pixels>> {
        let own = [
            &self.address,
            &self.password,
            &self.login,
            &self.name,
            &self.sending,
        ];
        let mut fields = own.into_iter().chain(self.servers.fields());
        let field = fields.find(|it| it.focus_handle(cx).is_focused(window))?;
        field.read(cx).place()
    }

    /// Whether Google's own page can be used instead of a password.
    pub fn offers_browser(&self, cx: &App) -> bool {
        let settings = &self.session.read(cx).settings;
        let is_registered = !registration(SignIn::Google, settings).client_id.is_empty();
        is_registered && self.is_with_google(cx) && !self.has_one_way(cx)
    }

    pub fn use_browser(&mut self, cx: &mut Context<Self>) {
        self.choose(Some(SignIn::Google), cx);
        self.connect(cx);
    }
}
