//! The servers of the form and the names to sign in with there.

use gpui::{App, Context, Div, Entity, div, prelude::*};
use letter_accounts::{Account, Endpoint, MailProvider, Security};
use rust_i18n::t;

use super::{AccountForm, hosting::domain};
use crate::shared::ui::{TextField, dp};

/// Shows what will be used. A field that the user did not touch follows the
/// address; one that was changed stays.
pub struct ServerFields {
    imap: Proposed,
    imap_name: Proposed,
    smtp: Proposed,
    smtp_name: Proposed,
    known: Known,
}

/// The servers that a known account brought, with an encryption that the port
/// alone does not always tell.
type Known = Option<(Endpoint, Endpoint)>;

struct Proposed {
    field: Entity<TextField>,
    /// What Letter wrote into the field last.
    filled: String,
}

impl Proposed {
    fn new(field: Entity<TextField>) -> Self {
        Self {
            field,
            filled: String::new(),
        }
    }

    /// What the user wants instead of the proposal.
    fn chosen<'a>(&self, cx: &'a App) -> Option<&'a str> {
        let text = self.field.read(cx).text().trim();
        (!text.is_empty() && text != self.filled).then_some(text)
    }

    fn propose(&mut self, text: String, cx: &mut Context<AccountForm>) {
        if self.chosen(cx).is_some() || self.filled == text {
            return;
        }
        self.field.update(cx, |field, cx| field.set_text(&text, cx));
        self.filled = text;
    }

    fn choose(&mut self, text: &str, cx: &mut Context<AccountForm>) {
        self.filled.clear();
        self.field.update(cx, |field, cx| field.set_text(text, cx));
    }
}

impl ServerFields {
    pub fn new(field: &mut impl FnMut(&'static str) -> Entity<TextField>) -> Self {
        Self {
            imap: Proposed::new(field("account.imap")),
            imap_name: Proposed::new(field("account.imap_name")),
            smtp: Proposed::new(field("account.smtp")),
            smtp_name: Proposed::new(field("account.smtp_name")),
            known: None,
        }
    }

    pub fn fields(&self) -> impl Iterator<Item = &Entity<TextField>> {
        let all = [&self.imap, &self.imap_name, &self.smtp, &self.smtp_name];
        all.into_iter().map(|it| &it.field)
    }

    /// The servers as entered, on top of the proposed ones.
    pub fn read(
        &self,
        (mut imap, mut smtp): (Endpoint, Endpoint),
        cx: &App,
    ) -> anyhow::Result<(Endpoint, Endpoint)> {
        let (known_imap, known_smtp) = self
            .known
            .as_ref()
            .map_or((None, None), |(imap, smtp)| (Some(imap), Some(smtp)));
        for (server, name, endpoint, known) in [
            (&self.imap, &self.imap_name, &mut imap, known_imap),
            (&self.smtp, &self.smtp_name, &mut smtp, known_smtp),
        ] {
            if let Some(server) = server.chosen(cx) {
                *endpoint = match known.filter(|it| written(it) == server) {
                    Some(known) => Endpoint {
                        username: endpoint.username.clone(),
                        ..known.clone()
                    },
                    None => parse_server(server, endpoint)?,
                };
            }
            if let Some(name) = name.chosen(cx) {
                name.clone_into(&mut endpoint.username);
            }
        }
        Ok((imap, smtp))
    }

    /// Whether the server for receiving is chosen and none of that service.
    pub fn is_elsewhere(&self, is_service: impl Fn(&MailProvider) -> bool, cx: &App) -> bool {
        self.imap.chosen(cx).is_some_and(|server| {
            let host = server.rsplit_once(':').map_or(server, |(host, _)| host);
            !MailProvider::of_server(host).is_some_and(is_service)
        })
    }

    /// Whether the user said under which name to sign in.
    pub fn has_own_name(&self, cx: &App) -> bool {
        self.imap_name.chosen(cx).is_some()
    }

    /// Takes the servers of an account over, and its names if they are the
    /// ones to sign in with.
    pub fn fill(&mut self, account: &Account, with_names: bool, cx: &mut Context<AccountForm>) {
        self.clear(cx);
        self.known = Some((account.imap.clone(), account.smtp.clone()));
        for (server, name, endpoint) in [
            (&mut self.imap, &mut self.imap_name, &account.imap),
            (&mut self.smtp, &mut self.smtp_name, &account.smtp),
        ] {
            server.choose(&written(endpoint), cx);
            if with_names {
                name.choose(&endpoint.username, cx);
            }
        }
    }

    pub fn clear(&mut self, cx: &mut Context<AccountForm>) {
        self.known = None;
        for it in [
            &mut self.imap,
            &mut self.imap_name,
            &mut self.smtp,
            &mut self.smtp_name,
        ] {
            it.choose("", cx);
        }
    }

    /// The fields, server beside name or, in a narrow card, one below another.
    fn part(&self, is_narrow: bool, cx: &Context<AccountForm>) -> Div {
        let pair = |server: (&str, &Proposed), name: (&str, &Proposed)| {
            div()
                .flex()
                .gap(dp(12.))
                .when(is_narrow, Styled::flex_col)
                .children([server, name].map(|(key, it)| {
                    let part = AccountForm::labelled(key, &it.field, cx).min_w_0();
                    part.when(!is_narrow, Styled::flex_1)
                }))
        };
        div()
            .flex()
            .flex_col()
            .gap(dp(16.))
            .child(pair(
                ("account.imap", &self.imap),
                ("account.imap_name", &self.imap_name),
            ))
            .child(pair(
                ("account.smtp", &self.smtp),
                ("account.smtp_name", &self.smtp_name),
            ))
    }
}

impl AccountForm {
    /// Both servers, and the password of the one for sending.
    pub(super) fn servers_part(&self, cx: &Context<Self>) -> Div {
        let own = Self::labelled("account.sending_password", &self.sending, cx);
        let hint = Self::label(t!("account.sending_password_hint").into_owned(), cx);
        self.servers.part(self.is_card, cx).child(own.child(hint))
    }

    /// Writes into the server fields what follows from the address.
    pub(super) fn propose_servers(&mut self, cx: &mut Context<Self>) {
        let is_complete = domain(self.address.read(cx).text()).is_some();
        let texts = if is_complete {
            let (imap, smtp) = self.endpoints(cx);
            let hosts = (written(&imap), written(&smtp));
            // An address of the own domain would be refused as a name.
            if self.missing_login(cx).is_some() {
                [hosts.0, String::new(), hosts.1, String::new()]
            } else {
                [hosts.0, imap.username, hosts.1, smtp.username]
            }
        } else {
            Default::default()
        };
        let servers = &mut self.servers;
        let fields = [
            &mut servers.imap,
            &mut servers.imap_name,
            &mut servers.smtp,
            &mut servers.smtp_name,
        ];
        for (field, text) in fields.into_iter().zip(texts) {
            field.propose(text, cx);
        }
    }
}

fn written(endpoint: &Endpoint) -> String {
    format!("{}:{}", endpoint.host, endpoint.port)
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
