mod html;
mod original;

use letter_accounts::{Account, Identity};
use letter_core::Address;
use lettre::{
    Message,
    message::{
        Attachment, Body, Mailbox, MultiPart, SinglePart,
        header::{ContentTransferEncoding, ContentType},
    },
};
use uuid::Uuid;

use crate::domain::{
    draft::Draft, error::MailError, message::AttachedFile, outgoing::OutgoingMail,
};

/// Turns drafts into messages that mail servers understand.
#[derive(Debug, Default, Clone, Copy)]
pub struct MimeComposer;

impl MimeComposer {
    /// The source of the message, as it would be sent. It names no blind copy.
    pub fn compose(self, account: &Account, draft: &Draft) -> Result<Vec<u8>, MailError> {
        Ok(Self::encode(account, draft)?.formatted())
    }

    /// Encodes the message for good, for the outbox.
    pub fn prepare(self, account: &Account, draft: &Draft) -> Result<OutgoingMail, MailError> {
        let message = Self::encode(account, draft)?;
        let envelope = message.envelope();
        let rfc_id = message
            .headers()
            .get_raw("Message-ID")
            .map(|id| id.trim_matches(['<', '>', ' ']).to_owned())
            .ok_or_else(|| MailError::InvalidDraft("it has no Message-ID".into()))?;
        Ok(OutgoingMail {
            rfc_id,
            subject: draft.subject.clone(),
            sender: envelope.from().map(ToString::to_string).unwrap_or_default(),
            recipients: envelope.to().iter().map(ToString::to_string).collect(),
            blind_copies: draft.bcc.clone(),
            raw: message.formatted(),
        })
    }

    pub(crate) fn encode(account: &Account, draft: &Draft) -> Result<Message, MailError> {
        if draft.recipients().next().is_none() {
            return Err(MailError::InvalidDraft("there is no recipient".into()));
        }
        if draft.html.is_some() || draft.original.is_some() {
            return Err(MailError::InvalidDraft(
                "formatted text and quoted messages cannot be encoded yet".into(),
            ));
        }
        let sender = Self::sender(account, draft)?;
        let mut builder = Message::builder()
            .from(Self::mailbox(&Address::new(&sender.name, &sender.email))?)
            .subject(&draft.subject)
            .message_id(Some(Self::new_id(&sender)));
        for recipient in &draft.to {
            builder = builder.to(Self::mailbox(recipient)?);
        }
        for recipient in &draft.cc {
            builder = builder.cc(Self::mailbox(recipient)?);
        }
        // They go into the envelope; the encoded message has no such header.
        for recipient in &draft.bcc {
            builder = builder.bcc(Self::mailbox(recipient)?);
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
        let text = SinglePart::plain(Self::body(draft, &sender));
        let message = if draft.files.is_empty() {
            builder.singlepart(text)
        } else {
            let parts = MultiPart::mixed().singlepart(text);
            let parts = draft.files.iter().try_fold(parts, |parts, file| {
                Ok::<_, MailError>(parts.singlepart(Self::attachment(file)?))
            })?;
            builder.multipart(parts)
        };
        message.map_err(|error| MailError::InvalidDraft(error.to_string()))
    }

    /// Every recipient sees it, so it names the domain of the sender and not
    /// this computer.
    fn new_id(sender: &Address) -> String {
        let domain = sender.email.rsplit_once('@').map_or("localhost", |it| it.1);
        format!("<{}@{domain}>", Uuid::new_v4().simple())
    }

    fn attachment(file: &AttachedFile) -> Result<SinglePart, MailError> {
        let kind = mime_guess::from_path(&file.name).first_or_octet_stream();
        let kind = ContentType::parse(kind.essence_str())
            .map_err(|error| MailError::InvalidDraft(error.to_string()))?;
        // Bytes always travel as base64, so text files arrive unchanged.
        let body = Body::new_with_encoding(file.data.clone(), ContentTransferEncoding::Base64)
            .map_err(|_| MailError::InvalidDraft(format!("\"{}\" cannot be encoded", file.name)))?;
        Ok(Attachment::new(file.name.clone()).body(body, kind))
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

    fn body(draft: &Draft, sender: &Identity) -> String {
        let signature = draft.signature.as_ref().unwrap_or(&sender.signature);
        if signature.is_empty() {
            draft.body.clone()
        } else {
            format!("{}\n\n-- \n{signature}", draft.body)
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
