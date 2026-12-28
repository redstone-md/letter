use letter_accounts::{Account, Credential, Security};
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Tokio1Executor,
    transport::smtp::authentication::{Credentials, Mechanism},
};
use secrecy::ExposeSecret;

use super::composing::MimeComposer;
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
        let builder = match server.security {
            Security::Tls => AsyncSmtpTransport::<Tokio1Executor>::relay(&server.host)?,
            Security::StartTls => {
                AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&server.host)?
            }
            Security::Plain => {
                AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&server.host)
            }
        };
        let (secret, mechanisms) = match credential {
            Credential::Password(password) => (password, vec![Mechanism::Plain, Mechanism::Login]),
            Credential::AccessToken(token) => (token, vec![Mechanism::Xoauth2]),
        };
        builder
            .port(server.port)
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
