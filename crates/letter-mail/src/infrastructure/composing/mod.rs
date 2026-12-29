use letter_accounts::Account;
use letter_core::Address;
use lettre::{
    Message,
    message::{
        Attachment, Body, Mailbox, MultiPart, SinglePart,
        header::{ContentTransferEncoding, ContentType},
    },
};
use uuid::Uuid;

use crate::domain::{draft::Draft, error::MailError, message::AttachedFile};

/// Turns drafts into messages that mail servers understand.
#[derive(Debug, Default, Clone, Copy)]
pub struct MimeComposer;

impl MimeComposer {
    /// The source of the message, as it would be sent.
    pub fn compose(self, account: &Account, draft: &Draft) -> Result<Vec<u8>, MailError> {
        Ok(Self::encode(account, draft)?.formatted())
    }

    pub(crate) fn encode(account: &Account, draft: &Draft) -> Result<Message, MailError> {
        if draft.to.is_empty() {
            return Err(MailError::InvalidDraft("there is no recipient".into()));
        }
        let main = || Address::new(&account.name, &account.address);
        let sender = draft.from.clone().unwrap_or_else(main);
        let mut builder = Message::builder()
            .from(Self::mailbox(&sender)?)
            .subject(&draft.subject)
            .message_id(Some(Self::new_id(&sender)));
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
        let text = SinglePart::plain(Self::body(account, draft));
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
