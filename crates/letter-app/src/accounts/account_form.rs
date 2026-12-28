use gpui::{Context, Entity, FontWeight, SharedString, Window, div, prelude::*, px};
use letter_accounts::{Account, Endpoint, Security, SignIn};
use letter_import::{ImportError, ImportedAccounts};
use rust_i18n::t;
use secrecy::SecretString;

use super::import_list::import_list;
use crate::{
    session::Session,
    shared::{
        palette::Palette,
        ui::{IconName, TextField, TextFieldEvent, icon},
    },
};

/// Connects a mailbox. Servers are guessed from the address and can be edited.
pub struct AccountForm {
    pub(super) session: Entity<Session>,
    name: Entity<TextField>,
    pub(super) address: Entity<TextField>,
    pub(super) password: Entity<TextField>,
    pub(super) imap: Entity<TextField>,
    pub(super) smtp: Entity<TextField>,
    pub(super) client_id: Entity<TextField>,
    pub(super) shows_servers: bool,
    /// The user has a work address that Microsoft hosts.
    pub(super) chose_microsoft: bool,
    pub(super) is_checking: bool,
    pub(super) found: Vec<Result<ImportedAccounts, ImportError>>,
    pub(super) has_scanned: bool,
}

impl AccountForm {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        let mut field = |key: &str| cx.new(|cx| TextField::new(t!(key), cx).labelled());
        let (name, address) = (field("account.name"), field("account.address"));
        let (imap, smtp) = (field("account.imap"), field("account.smtp"));
        let client_id = field("sign_in.client_id");
        let known_id = session
            .read(cx)
            .settings
            .sign_in
            .microsoft_client_id
            .clone();
        client_id.update(cx, |field, cx| field.set_text(&known_id, cx));
        let password = cx.new(|cx| {
            TextField::new(t!("account.password"), cx)
                .masked()
                .labelled()
        });
        for input in [&name, &address, &password, &imap, &smtp, &client_id] {
            cx.subscribe(input, |this, _, event: &TextFieldEvent, cx| {
                if *event == TextFieldEvent::Submitted {
                    this.connect(cx);
                }
                cx.notify();
            })
            .detach();
        }
        Self {
            session,
            name,
            address,
            password,
            imap,
            smtp,
            client_id,
            shows_servers: false,
            chose_microsoft: false,
            is_checking: false,
            found: Vec::new(),
            has_scanned: false,
        }
    }

    /// The account as entered. Empty server fields keep the guessed servers.
    fn account(&self, cx: &Context<Self>) -> anyhow::Result<Account> {
        let text = |field: &Entity<TextField>| field.read(cx).text().trim().to_owned();
        let mut account = Account::from_address(&text(&self.name), &text(&self.address))?;
        for (field, endpoint) in [
            (&self.imap, &mut account.imap),
            (&self.smtp, &mut account.smtp),
        ] {
            let entered = text(field);
            if !entered.is_empty() {
                *endpoint = Self::parse_server(&entered, endpoint)?;
            }
        }
        account.validate()?;
        Ok(account)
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
        if self.uses_microsoft(cx) {
            return self.sign_in(cx);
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
            session.add_account(account, password, cx, move |saved, cx| {
                form.update(cx, |form, cx| form.finish(saved, cx));
            });
        });
        cx.notify();
    }

    /// Microsoft's servers refuse passwords.
    pub(super) fn uses_microsoft(&self, cx: &Context<Self>) -> bool {
        self.chose_microsoft
            || self
                .account(cx)
                .is_ok_and(|account| account.sign_in == SignIn::Microsoft)
    }

    fn sign_in(&mut self, cx: &mut Context<Self>) {
        let text = |field: &Entity<TextField>| field.read(cx).text().trim().to_owned();
        let (name, address, client_id) =
            (text(&self.name), text(&self.address), text(&self.client_id));
        self.is_checking = true;
        let form = cx.entity();
        self.session.update(cx, |session, cx| {
            if !client_id.is_empty() {
                session.set_microsoft_id(&client_id, cx);
            }
            session.sign_in_with_microsoft(name, address, cx, move |saved, cx| {
                form.update(cx, |form, cx| form.finish(saved, cx));
            });
        });
        cx.notify();
    }

    fn finish(&mut self, saved: bool, cx: &mut Context<Self>) {
        self.is_checking = false;
        if saved {
            self.chose_microsoft = false;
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
        self.chose_microsoft = false;
        cx.notify();
    }

    pub(super) fn label(text: impl Into<SharedString>, cx: &Context<Self>) -> gpui::Div {
        div()
            .text_size(px(12.5))
            .text_color(Palette::of(cx).muted)
            .child(text.into())
    }

    pub(super) fn labelled(key: &str, field: &Entity<TextField>, cx: &Context<Self>) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(Self::label(t!(key).into_owned(), cx))
            .child(field.clone())
    }
}

impl Render for AccountForm {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let is_online = self.session.read(cx).services.is_online;
        let uses_microsoft = self.uses_microsoft(cx);
        let form = div()
            .w(px(420.))
            .py_8()
            .flex()
            .flex_col()
            .gap_4()
            .child(icon(IconName::Mail, px(34.), palette.accent))
            .child(
                div()
                    .text_size(px(24.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t!("account.title").into_owned()),
            )
            .child(Self::labelled("account.name", &self.name, cx))
            .child(Self::labelled("account.address", &self.address, cx))
            .map(|this| {
                if uses_microsoft {
                    this.child(self.microsoft_part(self.is_checking, cx))
                } else {
                    self.password_part(this, cx)
                }
            })
            .when(!is_online, |this| {
                this.child(Self::label(t!("account.demo").into_owned(), cx))
            })
            .child(import_list(self, cx));
        div()
            .id("account-page")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .items_start()
            .justify_center()
            .child(form)
    }
}
