use gpui::{App, Context, Entity, prelude::*};
use letter_accounts::{Account, AccountId, SendingPassword, SignIn, Stamp};
use letter_mail::FailureKind;

use super::{
    form_card::Joined,
    hosting::Hosting,
    import_list::{EditByHand, ImportList},
    provider_choice::ProviderChoice,
    servers::ServerFields,
};
use crate::{
    session::{Outcome, Page, Refusal, Session},
    shared::{
        errors::describe,
        ui::{TextField, TextFieldEvent},
    },
};

/// Connects a mailbox. Servers are guessed from the address and can be edited.
pub struct AccountForm {
    pub(super) session: Entity<Session>,
    pub(super) name: Entity<TextField>,
    pub(super) address: Entity<TextField>,
    pub(super) password: Entity<TextField>,
    /// For a server for sending that wants another one.
    pub(super) sending: Entity<TextField>,
    /// Which one a known mailbox used until now.
    pub(super) sending_kind: SendingPassword,
    /// The stamp that a mailbox of another program was shown with.
    pub(super) stamp: Option<Stamp>,
    /// The address at the service, for a domain that it only hosts.
    pub(super) login: Entity<TextField>,
    pub(super) servers: ServerFields,
    pub(super) client_id: Entity<TextField>,
    pub(super) client_secret: Entity<TextField>,
    /// The typed id cannot be one of Google.
    pub(super) is_id_wrong: bool,
    pub(super) shows_servers: bool,
    /// Who hosts the entered address, once that is known.
    pub(super) hosting: Hosting,
    /// How the user wants to sign in, when that differs from the usual way.
    pub(super) choice: Option<SignIn>,
    /// The service chosen by name.
    pub(super) provider: Option<ProviderChoice>,
    pub(super) is_checking: bool,
    /// Which try the form waits for. An answer to what was changed since tells
    /// nothing any more.
    pub(super) attempt: u32,
    /// Why the last try did not succeed. It stands until the next one.
    pub(super) refusal: Option<Refusal>,
    pub(super) shows_answer: bool,
    import: Entity<ImportList>,
    /// Drawn as a card in the setting up instead of as a page.
    pub(super) is_card: bool,
    /// So many logins were refused one after another.
    pub(super) refusals: u8,
    /// A mailbox that only needs its password again.
    pub(super) renewed: Option<Account>,
    /// The password is the next thing to type.
    pub(super) wants_password: bool,
}

impl AccountForm {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |this, session, cx| {
            if session.read(cx).repairing.is_some()
                && let Some(account) = session.update(cx, |session, _| session.repairing.take())
            {
                this.renew(account, cx);
            } else if session.read(cx).page != Page::AddAccount {
                this.renewed = None;
            }
            cx.notify();
        })
        .detach();
        let mut field = |key: &'static str| cx.new(|cx| TextField::new(key, cx).labelled());
        let (name, address) = (field("account.name"), field("account.address"));
        let login = field("account.login");
        let servers = ServerFields::new(&mut field);
        let client_id = field("sign_in.client_id");
        let mut secret =
            |key: &'static str| cx.new(|cx| TextField::new(key, cx).masked().labelled());
        let client_secret = secret("sign_in.client_secret");
        let password = secret("account.password");
        let sending = secret("account.sending_password");
        let texts = [
            &name,
            &address,
            &password,
            &sending,
            &login,
            &client_id,
            &client_secret,
        ];
        for input in texts.into_iter().chain(servers.fields()) {
            cx.subscribe(input, |this, _, event: &TextFieldEvent, cx| {
                if *event == TextFieldEvent::Submitted {
                    this.connect(cx);
                }
                cx.notify();
            })
            .detach();
        }
        cx.subscribe(&client_id, |this, _, event: &TextFieldEvent, _| {
            this.is_id_wrong &= *event != TextFieldEvent::Changed;
        })
        .detach();
        for input in [&address, &password, &sending, &login] {
            cx.subscribe(input, |this, _, event: &TextFieldEvent, cx| {
                if *event == TextFieldEvent::Changed {
                    this.forget_try(cx);
                }
            })
            .detach();
        }
        cx.subscribe(&address, |this, _, event: &TextFieldEvent, cx| {
            if *event == TextFieldEvent::Changed {
                this.look_up(cx);
                this.propose_servers(cx);
            }
        })
        .detach();
        cx.subscribe(&login, |this, _, _: &TextFieldEvent, cx| {
            this.propose_servers(cx)
        })
        .detach();
        let import = cx.new(|cx| ImportList::new(session.clone(), cx));
        cx.subscribe(&import, |this, _, EditByHand(account, brought), cx| {
            this.leave_try(cx);
            this.provider = None;
            this.fill(account, cx);
            this.bring(brought.as_ref(), cx);
        })
        .detach();
        Self {
            session,
            name,
            address,
            password,
            sending,
            sending_kind: SendingPassword::Same,
            stamp: None,
            login,
            servers,
            client_id,
            client_secret,
            is_id_wrong: false,
            shows_servers: false,
            hosting: Hosting::default(),
            choice: None,
            provider: None,
            is_checking: false,
            attempt: 0,
            refusal: None,
            shows_answer: false,
            import,
            is_card: false,
            refusals: 0,
            renewed: None,
            wants_password: false,
        }
    }

    pub fn import(&self) -> &Entity<ImportList> {
        &self.import
    }

    /// The account as entered. Empty server fields keep the guessed servers.
    pub(super) fn account(&self, cx: &App) -> anyhow::Result<Account> {
        let (imap, smtp) = self.servers.read(self.endpoints(cx), cx)?;
        let name = self.name.read(cx).text();
        let mut account = Account::new(name, self.address.read(cx).text(), imap, smtp)?;
        if let Some(stamp) = &self.stamp {
            account.stamp = stamp.clone();
        }
        Ok(account)
    }

    pub(super) fn connect(&mut self, cx: &mut Context<Self>) {
        if self.is_checking {
            return;
        }
        let service = self.service(cx);
        if !service.is_password() {
            return self.sign_in(service, cx);
        }
        let account = match self.account(cx) {
            Ok(account) => account,
            Err(error) => {
                self.refusal = Some(Refusal::of_entry(describe(&error)));
                cx.notify();
                return;
            }
        };
        if let Some(words) = self.missing_login(cx) {
            self.refusal = Some(Refusal::of_entry(words));
            cx.notify();
            return;
        }
        let passwords = self.passwords(cx);
        self.is_checking = true;
        self.attempt += 1;
        let attempt = self.attempt;
        self.refusal = None;
        self.shows_answer = false;
        let form = cx.entity();
        let id = account.id.clone();
        let is_page = !self.is_card;
        self.session.update(cx, |session, cx| {
            session.dismiss_notice(cx);
            session.try_password(account, passwords, cx, move |session, outcome, cx| {
                if outcome == Ok(true) && is_page {
                    session.show_new_mail(cx);
                    session.tell_sending_fault(&id, cx);
                }
                // The form reads the session, which is busy until this ends.
                cx.defer(move |cx| {
                    form.update(cx, |form, cx| {
                        if form.awaits(attempt, &id, &outcome, cx) {
                            form.settle(id, outcome, cx);
                        }
                    });
                });
            });
        });
        cx.notify();
    }

    pub(super) fn settle(&mut self, id: AccountId, outcome: Outcome, cx: &mut Context<Self>) {
        let is_saved = outcome == Ok(true);
        self.refusal = outcome.err();
        // What was guessed from the address may be wrong.
        let is_wrong_server = |it: &Refusal| {
            let is_elsewhere = matches!(
                it.kind,
                Some(FailureKind::Offline | FailureKind::KeyStore | FailureKind::DiskFull)
            );
            !it.is_login && !is_elsewhere
        };
        self.shows_servers |= self.refusal.as_ref().is_some_and(is_wrong_server);
        let is_login = self.refusal.as_ref().is_some_and(|it| it.is_login);
        self.refusals = if is_login {
            self.refusals.saturating_add(1)
        } else {
            0
        };
        self.finish(is_saved, cx);
        if is_saved {
            cx.emit(Joined(id));
        }
    }
}
