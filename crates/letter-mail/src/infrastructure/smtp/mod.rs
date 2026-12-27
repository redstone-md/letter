use letter_accounts::{Account, Security};
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Mailbox, header},
    transport::smtp::authentication::Credentials,
};
use secrecy::{ExposeSecret, SecretString};

use crate::domain::{address::Address, draft::Draft, error::MailError};

/// Encodes drafts and hands them to the account's SMTP server.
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
        let message = Self::encode(account, draft)?;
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

    fn encode(account: &Account, draft: &Draft) -> Result<Message, MailError> {
        if draft.to.is_empty() {
            return Err(MailError::InvalidDraft("there is no recipient".into()));
        }
        let mut builder = Message::builder()
            .from(Self::mailbox(&Address::new(
                &account.name,
                &account.address,
            ))?)
            .subject(&draft.subject)
            .message_id(None)
            .header(header::ContentType::TEXT_PLAIN);
        for recipient in &draft.to {
            builder = builder.to(Self::mailbox(recipient)?);
        }
        for recipient in &draft.cc {
            builder = builder.cc(Self::mailbox(recipient)?);
        }
        if let Some(parent) = &draft.in_reply_to {
            builder = builder.in_reply_to(format!("<{parent}>"));
        }
        if !draft.references.is_empty() {
            let references: Vec<String> = draft
                .references
                .iter()
                .map(|id| format!("<{id}>"))
                .collect();
            builder = builder.references(references.join(" "));
        }
        builder
            .body(Self::body(account, draft))
            .map_err(|error| MailError::InvalidDraft(error.to_string()))
    }

    fn body(account: &Account, draft: &Draft) -> String {
        if account.signature.is_empty() {
            draft.body.clone()
        } else {
            format!("{}\n\n-- \n{}", draft.body, account.signature)
        }
    }

    fn mailbox(address: &Address) -> Result<Mailbox, MailError> {
        let email = address.email.parse().map_err(|_| {
            MailError::InvalidDraft(format!("\"{}\" is not an address", address.email))
        })?;
        let name = (!address.name.is_empty()).then(|| address.name.clone());
        Ok(Mailbox::new(name, email))
    }
}
