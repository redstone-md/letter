use std::net::Ipv4Addr;

use letter_accounts::{Account, Credential, Security};
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Tokio1Executor,
    transport::smtp::{
        authentication::{Credentials, Mechanism},
        client::Tls,
        extension::ClientId,
    },
};
use secrecy::ExposeSecret;

use super::{composing::MimeComposer, trust};
use crate::domain::{draft::Draft, error::MailError};

/// Hands messages to the account's SMTP server.
#[derive(Debug, Default, Clone, Copy)]
pub struct SmtpSender;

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
        let tls = match server.security {
            Security::Tls => Tls::Wrapper(trust::for_smtp(server)?),
            Security::StartTls => Tls::Required(trust::for_smtp(server)?),
            Security::Plain => Tls::None,
        };
        let (secret, mechanisms) = match credential {
            Credential::Password(password) => (password, vec![Mechanism::Plain, Mechanism::Login]),
            Credential::AccessToken(token) => (token, vec![Mechanism::Xoauth2]),
        };
        AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&server.host)
            .port(server.port)
            .tls(tls)
            // The name of this computer concerns nobody.
            .hello_name(ClientId::Ipv4(Ipv4Addr::LOCALHOST))
            .credentials(Credentials::new(
                server.username.clone(),
                secret.expose_secret().to_owned(),
            ))
            .authentication(mechanisms)
            .build()
            .send(message)
            .await?;
        Ok(raw)
    }
}
