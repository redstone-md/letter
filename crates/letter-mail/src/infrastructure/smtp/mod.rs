mod answers;
mod transmission;

use std::net::Ipv4Addr;

use letter_accounts::{Account, Credential, Security};
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Tokio1Executor,
    transport::smtp::{
        authentication::{Credentials, Mechanism},
        extension::ClientId,
    },
};
use secrecy::ExposeSecret;

pub use transmission::SmtpPatience;

use super::composing::MimeComposer;
use crate::domain::{draft::Draft, error::MailError};

/// Hands messages to the account's SMTP server.
#[derive(Debug, Default, Clone, Copy)]
pub struct SmtpSender {
    pub patience: SmtpPatience,
}

impl SmtpSender {
    /// Sends the draft and returns its exact source, for the Sent folder.
    pub async fn send(
        self,
        account: &Account,
        credential: &Credential,
        draft: &Draft,
    ) -> Result<Vec<u8>, MailError> {
        let message = MimeComposer::encode(account, draft)?;
        let raw = message.formatted();
        let server = &account.smtp;
        let builder = match server.security {
            Security::Tls => AsyncSmtpTransport::<Tokio1Executor>::relay(&server.host)?,
            Security::StartTls => {
                AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&server.host)?
            }
            Security::Plain => {
                AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&server.host)
            }
        };
        let (credentials, mechanisms) = login(account, credential);
        builder
            .port(server.port)
            .hello_name(greeting())
            .credentials(credentials)
            .authentication(mechanisms)
            .build()
            .send(message)
            .await?;
        Ok(raw)
    }
}

/// How this computer introduces itself. Its real name would stand in the headers
/// of every message.
fn greeting() -> ClientId {
    ClientId::Ipv4(Ipv4Addr::LOCALHOST)
}

fn login(account: &Account, credential: &Credential) -> (Credentials, Vec<Mechanism>) {
    let (secret, mechanisms) = match credential {
        Credential::Password(password) => (password, vec![Mechanism::Plain, Mechanism::Login]),
        Credential::AccessToken(token) => (token, vec![Mechanism::Xoauth2]),
    };
    let name = account.smtp.username.clone();
    let credentials = Credentials::new(name, secret.expose_secret().to_owned());
    (credentials, mechanisms)
}
