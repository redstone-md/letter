use letter_accounts::{Account, Security};
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Tokio1Executor,
    transport::smtp::authentication::Credentials,
};
use secrecy::{ExposeSecret, SecretString};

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
        password: &SecretString,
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
        builder
            .port(server.port)
            .credentials(Credentials::new(
                server.username.clone(),
                password.expose_secret().to_owned(),
            ))
            .build()
            .send(message)
            .await?;
        Ok(raw)
    }
}
