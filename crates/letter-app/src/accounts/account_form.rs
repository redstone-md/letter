use gpui::{Context, Entity, SharedString, Window, div, prelude::*};
use letter_accounts::{Account, AccountId, SignIn, typed_password};
use letter_mail::FailureKind;
use rust_i18n::t;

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
        palette::Palette,
        ui::{TextField, TextFieldEvent, TypeScale, dp, page_head},
    },
};

/// As wide as the column of the settings.
const FORM: f32 = 632.;

/// Connects a mailbox. Servers are guessed from the address and can be edited.
pub struct AccountForm {
    pub(super) session: Entity<Session>,
    pub(super) name: Entity<TextField>,
    pub(super) address: Entity<TextField>,
    pub(super) password: Entity<TextField>,
    /// The address at the service, for a domain that it only hosts.
    pub(super) login: Entity<TextField>,
    pub(super) servers: ServerFields,
    pub(super) client_id: Entity<TextField>,
    pub(super) client_secret: Entity<TextField>,
    pub(super) shows_servers: bool,
    /// Who hosts the entered address, once that is known.
    pub(super) hosting: Hosting,
    /// How the user wants to sign in, when that differs from the usual way.
    pub(super) choice: Option<SignIn>,
    /// The service chosen by name.
    pub(super) provider: Option<ProviderChoice>,
    pub(super) is_checking: bool,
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
        let texts = [
            &name,
            &address,
            &password,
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
        cx.subscribe(&import, |this, _, EditByHand(account), cx| {
            this.fill(account, cx)
        })
        .detach();
        Self {
            session,
            name,
            address,
            password,
            login,
            servers,
            client_id,
            client_secret,
            shows_servers: false,
            hosting: Hosting::default(),
            choice: None,
            provider: None,
            is_checking: false,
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
    pub(super) fn account(&self, cx: &Context<Self>) -> anyhow::Result<Account> {
        let (imap, smtp) = self.servers.read(self.endpoints(cx), cx)?;
        let name = self.name.read(cx).text();
        Ok(Account::new(
            name,
            self.address.read(cx).text(),
            imap,
            smtp,
        )?)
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
        let password = typed_password(self.password.read(cx).text(), self.provider(cx));
        self.is_checking = true;
        self.refusal = None;
        self.shows_answer = false;
        let form = cx.entity();
        let id = account.id.clone();
        let is_page = !self.is_card;
        self.session.update(cx, |session, cx| {
            session.dismiss_notice(cx);
            session.try_password(account, password, cx, move |session, outcome, cx| {
                if outcome == Ok(true) && is_page {
                    session.show_new_mail(cx);
                }
                // The form reads the session, which is busy until this ends.
                cx.defer(move |cx| form.update(cx, |form, cx| form.settle(id, outcome, cx)));
            });
        });
        cx.notify();
    }

    fn settle(&mut self, id: AccountId, outcome: Outcome, cx: &mut Context<Self>) {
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

    pub(super) fn label(text: impl Into<SharedString>, cx: &Context<Self>) -> gpui::Div {
        div()
            .type_note()
            .text_color(Palette::of(cx).muted)
            .child(text.into())
    }

    pub(super) fn labelled(key: &str, field: &Entity<TextField>, cx: &Context<Self>) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .gap(dp(4.))
            .child(Self::label(t!(key).into_owned(), cx))
            .child(field.clone())
    }
}

fn divider(cx: &Context<AccountForm>) -> gpui::Div {
    div().h(gpui::px(1.)).flex_none().bg(Palette::of(cx).border)
}

impl Render for AccountForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(account) = self.renewed.clone() {
            return self.renewal_page(&account, window, cx);
        }
        if self.is_card {
            return self.card(window, cx);
        }
        let session = self.session.read(cx);
        let is_online = session.services.is_online;
        // Whoever has no mailbox yet is best helped with all of them at once.
        let imports_first = self.import.read(cx).stands_first();
        let import = || self.import.clone();
        let service = self.service(cx);
        let form = div()
            .w(dp(FORM))
            .max_w_full()
            .py(dp(24.))
            .flex()
            .flex_col()
            .gap(dp(16.))
            .when(imports_first, |this| {
                this.child(import()).child(divider(cx))
            })
            .child(self.provider_part(cx))
            .child(Self::labelled("account.name", &self.name, cx))
            .child(Self::labelled("account.address", &self.address, cx))
            .children(self.provider(cx).map(|provider| {
                let found = t!("account.found", service = provider.name);
                Self::label(found.into_owned(), cx)
            }))
            .children(self.elsewhere_part(cx))
            .map(|this| {
                if service.is_password() {
                    self.password_part(this, cx)
                } else {
                    this.child(self.browser_part(service, cx))
                }
            })
            .when(!is_online, |this| {
                this.child(Self::label(t!("account.demo").into_owned(), cx))
            })
            .when(!imports_first, |this| {
                this.child(divider(cx)).child(import())
            });
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(page_head(t!("account.title").into_owned(), cx))
            .child(
                div()
                    .id("account-page")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(dp(24.))
                    .flex()
                    .items_start()
                    .justify_center()
                    .child(form),
            )
    }
}
