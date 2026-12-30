use gpui::{Context, Entity, SharedString, Window, div, prelude::*};
use letter_accounts::{Account, Endpoint, Security, SignIn};
use rust_i18n::t;
use secrecy::SecretString;

use super::{
    hosting::Hosting,
    import_list::{EditByHand, ImportList},
    provider_choice::ProviderChoice,
};
use crate::{
    session::{Page, Session},
    shared::{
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
    pub(super) imap: Entity<TextField>,
    pub(super) smtp: Entity<TextField>,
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
    import: Entity<ImportList>,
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
        let (imap, smtp) = (field("account.imap"), field("account.smtp"));
        let client_id = field("sign_in.client_id");
        let mut secret =
            |key: &'static str| cx.new(|cx| TextField::new(key, cx).masked().labelled());
        let client_secret = secret("sign_in.client_secret");
        let password = secret("account.password");
        for input in [
            &name,
            &address,
            &password,
            &imap,
            &smtp,
            &client_id,
            &client_secret,
        ] {
            cx.subscribe(input, |this, _, event: &TextFieldEvent, cx| {
                if *event == TextFieldEvent::Submitted {
                    this.connect(cx);
                }
                cx.notify();
            })
            .detach();
        }
        cx.subscribe(&address, |this, _, _: &TextFieldEvent, cx| this.look_up(cx))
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
            imap,
            smtp,
            client_id,
            client_secret,
            shows_servers: false,
            hosting: Hosting::default(),
            choice: None,
            provider: None,
            is_checking: false,
            import,
            renewed: None,
            wants_password: false,
        }
    }

    /// The account as entered. Empty server fields keep the guessed servers.
    pub(super) fn account(&self, cx: &Context<Self>) -> anyhow::Result<Account> {
        let text = |field: &Entity<TextField>| field.read(cx).text().trim().to_owned();
        let (name, address) = (text(&self.name), text(&self.address));
        let (mut imap, mut smtp) = self.hosting.endpoints(&address);
        for (field, endpoint) in [(&self.imap, &mut imap), (&self.smtp, &mut smtp)] {
            let entered = text(field);
            if !entered.is_empty() {
                *endpoint = Self::parse_server(&entered, endpoint)?;
            }
        }
        Ok(Account::new(&name, &address, imap, smtp)?)
    }

    /// Reads `host` or `host:port`. Ports 143 and 587 mean STARTTLS.
    fn parse_server(text: &str, guess: &Endpoint) -> anyhow::Result<Endpoint> {
        let (host, port) = match text.rsplit_once(':') {
            Some((host, port)) => (
                host,
                port.parse()
                    .map_err(|_| anyhow::anyhow!(t!("account.bad_port", server = text)))?,
            ),
            None => (text, guess.port),
        };
        let is_local = matches!(host, "localhost" | "127.0.0.1");
        let security = match port {
            // A mail bridge on this computer; nothing crosses the network.
            _ if is_local => Security::Plain,
            143 | 587 => Security::StartTls,
            _ => Security::Tls,
        };
        Ok(Endpoint::new(host, port, security, &guess.username))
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
                self.session.update(cx, |session, cx| {
                    session.report(error);
                    cx.notify();
                });
                return;
            }
        };
        let password = SecretString::from(self.password.read(cx).text().to_owned());
        self.is_checking = true;
        let form = cx.entity();
        self.session.update(cx, |session, cx| {
            session.dismiss_notice(cx);
            session.add_account(account, password, cx, move |outcome, cx| {
                form.update(cx, |form, cx| {
                    // What was guessed from the address may be wrong.
                    form.shows_servers |= matches!(outcome, Err(refusal) if !refusal.is_login);
                    form.finish(*outcome == Ok(true), cx);
                });
            });
        });
        cx.notify();
    }

    pub(super) fn finish(&mut self, saved: bool, cx: &mut Context<Self>) {
        self.is_checking = false;
        if saved {
            self.choice = None;
            self.renewed = None;
            self.hosting = Hosting::default();
            let fields = [
                &self.name,
                &self.address,
                &self.password,
                &self.imap,
                &self.smtp,
            ];
            for field in fields {
                field.update(cx, |field, cx| field.set_text("", cx));
            }
        }
        cx.notify();
    }

    /// Fills the form from another client. Its password is never read.
    pub(super) fn fill(&mut self, account: &Account, cx: &mut Context<Self>) {
        let server = |endpoint: &Endpoint| format!("{}:{}", endpoint.host, endpoint.port);
        for (field, text) in [
            (&self.name, account.name.clone()),
            (&self.address, account.address.clone()),
            (&self.imap, server(&account.imap)),
            (&self.smtp, server(&account.smtp)),
        ] {
            field.update(cx, |field, cx| field.set_text(&text, cx));
        }
        self.shows_servers = true;
        self.choice = None;
        cx.notify();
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
            .children(
                self.hosting
                    .name(self.address.read(cx).text())
                    .map(|name| Self::label(t!("account.found", service = name).into_owned(), cx)),
            )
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
