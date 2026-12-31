//! The servers of the form and the names to sign in with there.

use gpui::{App, Context, Div, Entity, div, prelude::*};
use letter_accounts::{Account, Endpoint, Security};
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
}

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
        for (server, name, endpoint) in [
            (&self.imap, &self.imap_name, &mut imap),
            (&self.smtp, &self.smtp_name, &mut smtp),
        ] {
            if let Some(server) = server.chosen(cx) {
                *endpoint = parse_server(server, endpoint)?;
            }
            if let Some(name) = name.chosen(cx) {
                name.clone_into(&mut endpoint.username);
            }
        }
        Ok((imap, smtp))
    }

    /// Whether the user said under which name to sign in.
    pub fn has_own_name(&self, cx: &App) -> bool {
        self.imap_name.chosen(cx).is_some()
    }

    /// Takes the servers of an account over, and its names if they are the
    /// ones to sign in with.
    pub fn fill(&mut self, account: &Account, with_names: bool, cx: &mut Context<AccountForm>) {
        self.clear(cx);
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
        for it in [
            &mut self.imap,
            &mut self.imap_name,
            &mut self.smtp,
            &mut self.smtp_name,
        ] {
            it.choose("", cx);
        }
    }

    pub fn part(&self, cx: &Context<AccountForm>) -> Div {
        let pair = |server: (&str, &Proposed), name: (&str, &Proposed)| {
            div().flex().gap(dp(12.)).children(
                [server, name]
                    .map(|(key, it)| AccountForm::labelled(key, &it.field, cx).flex_1().min_w_0()),
            )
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
