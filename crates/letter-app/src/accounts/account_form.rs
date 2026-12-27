use gpui::{Context, Entity, FontWeight, SharedString, Window, div, prelude::*, px};
use letter_accounts::{Account, Endpoint, Security};
use letter_import::{ImportError, ImportedAccounts};
use rust_i18n::t;
use secrecy::SecretString;

use super::import_list::import_list;
use crate::{
    session::Session,
    shared::{
        palette::Palette,
        ui::{Button, IconName, TextField, TextFieldEvent, icon},
    },
};

/// Connects a mailbox. Servers are guessed from the address and can be edited.
pub struct AccountForm {
    pub(super) session: Entity<Session>,
    name: Entity<TextField>,
    address: Entity<TextField>,
    password: Entity<TextField>,
    imap: Entity<TextField>,
    smtp: Entity<TextField>,
    shows_servers: bool,
    is_checking: bool,
    pub(super) found: Vec<Result<ImportedAccounts, ImportError>>,
    pub(super) has_scanned: bool,
}

impl AccountForm {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        let mut field = |key: &str| cx.new(|cx| TextField::new(t!(key), cx).labelled());
        let (name, address) = (field("account.name"), field("account.address"));
        let (imap, smtp) = (field("account.imap"), field("account.smtp"));
        let password = cx.new(|cx| {
            TextField::new(t!("account.password"), cx)
                .masked()
                .labelled()
        });
        for input in [&name, &address, &password, &imap, &smtp] {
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
            shows_servers: false,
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

    fn connect(&mut self, cx: &mut Context<Self>) {
        if self.is_checking {
            return;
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

    fn finish(&mut self, saved: bool, cx: &mut Context<Self>) {
        self.is_checking = false;
        if saved {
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
        cx.notify();
    }

    fn label(text: impl Into<SharedString>, cx: &Context<Self>) -> gpui::Div {
        div()
            .text_size(px(12.5))
            .text_color(Palette::of(cx).muted)
            .child(text.into())
    }

    fn labelled(key: &str, field: &Entity<TextField>, cx: &Context<Self>) -> gpui::Div {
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
        let filled = !self.address.read(cx).text().trim().is_empty()
            && !self.password.read(cx).text().is_empty();
        let connect_label = if self.is_checking {
            t!("account.checking")
        } else {
            t!("account.connect")
        };
        let form =
            div()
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
                .child(Self::labelled("account.password", &self.password, cx))
                .child(Self::label(t!("account.password_hint").into_owned(), cx))
                .when(self.shows_servers, |this| {
                    this.child(Self::labelled("account.imap", &self.imap, cx))
                        .child(Self::labelled("account.smtp", &self.smtp, cx))
                })
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            Button::new("connect", connect_label)
                                .primary()
                                .disabled(!filled || !is_online || self.is_checking)
                                .on_click(cx.listener(|this, _, _, cx| this.connect(cx))),
                        )
                        .child(Button::new("servers", t!("account.servers")).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.shows_servers = !this.shows_servers;
                                cx.notify();
                            }),
                        )),
                )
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
