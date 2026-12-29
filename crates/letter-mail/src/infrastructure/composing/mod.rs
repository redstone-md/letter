//! Turns drafts into messages that mail servers and other programs understand.

mod body;
mod calendar;
mod date;
mod draft_copy;
mod embedding;
mod files;
mod html;
mod look;
mod original;
mod own_copy;
mod pictures;
mod sameness;

use letter_accounts::{Account, Identity};
use letter_core::Address;
use lettre::{
    Message,
    address::Envelope,
    message::{Mailbox, MessageBuilder, MultiPart, header::MessageId},
};
use url::Host;

pub use self::own_copy::DraftCopy;
use self::{body::Text, files::Files};
pub(crate) use self::{
    calendar::{Reply, invited},
    date::redated,
    draft_copy::{DraftVersion, version_digest},
    original::without_blind_copies,
    sameness::says_the_same,
};
use crate::domain::{
    draft::{Draft, Original},
    error::MailError,
    outgoing::OutgoingMail,
};

#[derive(Debug, Default, Clone, Copy)]
pub struct MimeComposer;

impl MimeComposer {
    /// The source of the message, as it would be sent. It names no blind copy.
    pub fn compose(self, account: &Account, draft: &Draft) -> Result<Vec<u8>, MailError> {
        Ok(Self::encode(account, draft)?.formatted())
    }

    /// Encodes the message for good, for the outbox.
    pub fn prepare(self, account: &Account, draft: &Draft) -> Result<OutgoingMail, MailError> {
        Self::outgoing(draft, Self::encode(account, draft)?)
    }

    /// `prepare` with a text of its own in place of the one of the draft.
    pub(crate) fn prepare_with(
        self,
        account: &Account,
        draft: &Draft,
        text: MultiPart,
    ) -> Result<OutgoingMail, MailError> {
        let recipients = Self::recipients(draft)?;
        let message = Self::finish(account, draft, Some(recipients), |builder, _| {
            Ok(builder.multipart(text))
        })?;
        Self::outgoing(draft, message)
    }

    fn outgoing(draft: &Draft, message: Message) -> Result<OutgoingMail, MailError> {
        let envelope = message.envelope();
        Ok(OutgoingMail {
            rfc_id: rfc_id(&message)?,
            subject: draft.subject.clone(),
            sender: envelope.from().map(ToString::to_string).unwrap_or_default(),
            recipients: envelope.to().iter().map(ToString::to_string).collect(),
            blind_copies: draft.bcc.clone(),
            raw: message.formatted(),
        })
    }

    pub(crate) fn encode(account: &Account, draft: &Draft) -> Result<Message, MailError> {
        if let Some(Original::Attached(message)) = &draft.original
            && message.data.is_empty()
        {
            return Err(MailError::InvalidDraft(format!(
                "\"{}\" has not been read yet",
                message.name
            )));
        }
        Self::build(account, draft, Some(Self::recipients(draft)?))
    }

    fn recipients(draft: &Draft) -> Result<Vec<lettre::Address>, MailError> {
        let mut recipients: Vec<lettre::Address> = Vec::new();
        for recipient in draft.recipients() {
            let recipient = mailbox(recipient)?.email;
            // In To and in Bcc: one copy is enough.
            if !recipients.contains(&recipient) {
                recipients.push(recipient);
            }
        }
        if recipients.is_empty() {
            return Err(MailError::InvalidDraft("there is no recipient".into()));
        }
        Ok(recipients)
    }

    /// `recipients` is the envelope. Without it the message is not for sending.
    fn build(
        account: &Account,
        draft: &Draft,
        recipients: Option<Vec<lettre::Address>>,
    ) -> Result<Message, MailError> {
        Self::finish(account, draft, recipients, |builder, signature| {
            let text = Text::of(draft, draft.signature.as_deref().unwrap_or(signature));
            Ok(match Files::of(draft)? {
                Some(files) => builder.multipart(files.below(text)),
                None => match text {
                    Text::Plain(text) => builder.singlepart(text),
                    Text::Designed(text) => builder.multipart(text),
                },
            })
        })
    }

    /// Writes the headers. `fill` adds everything below them; it gets the
    /// signature of the sender.
    fn finish(
        account: &Account,
        draft: &Draft,
        recipients: Option<Vec<lettre::Address>>,
        fill: impl FnOnce(
            MessageBuilder,
            &str,
        ) -> Result<Result<Message, lettre::error::Error>, MailError>,
    ) -> Result<Message, MailError> {
        let sender = sender(account, draft)?;
        let from = mailbox(&Address::new(&sender.name, &sender.email))?;
        let recipients = recipients.unwrap_or_else(|| vec![from.email.clone()]);
        let envelope = Envelope::new(Some(from.email.clone()), recipients).map_err(invalid)?;
        let domain = from.email.domain().to_owned();
        let mut builder = Message::builder()
            .envelope(envelope)
            .from(from)
            .subject(&draft.subject)
            .message_id(None);
        for recipient in &draft.to {
            builder = builder.to(mailbox(recipient)?);
        }
        for recipient in &draft.cc {
            builder = builder.cc(mailbox(recipient)?);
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
        let mut message = fill(builder, &sender.signature)?.map_err(invalid)?;
        name_after(&mut message, &domain)?;
        Ok(message)
    }
}

/// The generated id does not end with the domain of the sender, which spam
/// filters distrust. The header takes only the ASCII spelling of a domain.
fn name_after(message: &mut Message, domain: &str) -> Result<(), MailError> {
    let domain = Host::parse(domain).map_err(invalid)?;
    let generated = rfc_id(message)?;
    let unique = generated.split('@').next().unwrap_or_default();
    let id = MessageId::from(format!("<{unique}@{domain}>"));
    message.headers_mut().set(id);
    Ok(())
}

/// Without angle brackets.
fn rfc_id(message: &Message) -> Result<String, MailError> {
    message
        .headers()
        .get_raw("Message-ID")
        .map(|id| id.trim_matches(['<', '>', ' ']).to_owned())
        .ok_or_else(|| MailError::InvalidDraft("it has no Message-ID".into()))
}

/// Only the user's own addresses can send, whatever a draft says.
fn sender(account: &Account, draft: &Draft) -> Result<Identity, MailError> {
    let Some(from) = &draft.from else {
        return Ok(account.main_identity());
    };
    let known = account.identity_of(&from.email).ok_or_else(|| {
        MailError::InvalidDraft(format!(
            "\"{}\" is not an address of this account",
            from.email
        ))
    })?;
    Ok(Identity {
        name: if from.name.is_empty() {
            known.name
        } else {
            from.name.clone()
        },
        ..known
    })
}

fn mailbox(address: &Address) -> Result<Mailbox, MailError> {
    let email = address
        .email
        .parse()
        .map_err(|_| MailError::InvalidDraft(format!("\"{}\" is not an address", address.email)))?;
    let name = (!address.name.is_empty()).then(|| address.name.clone());
    Ok(Mailbox::new(name, email))
}

fn invalid(error: impl std::fmt::Display) -> MailError {
    MailError::InvalidDraft(error.to_string())
}
