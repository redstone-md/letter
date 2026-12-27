use super::{
    address::Address,
    message::{AttachedFile, Message},
};

/// An outgoing message before it is encoded.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Draft {
    pub to: Vec<Address>,
    pub cc: Vec<Address>,
    pub subject: String,
    pub body: String,
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
    pub files: Vec<AttachedFile>,
}

impl Draft {
    /// Addresses everyone in the conversation except the sender.
    pub fn reply_to(message: &Message, owner: &str, body: impl Into<String>) -> Self {
        let mut to: Vec<Address> = Vec::new();
        for person in std::iter::once(&message.from).chain(&message.recipients) {
            if !person.is(owner) && !to.iter().any(|known| known.is(&person.email)) {
                to.push(person.clone());
            }
        }
        if to.is_empty() {
            to.push(message.from.clone());
        }
        let subject = if message.subject.to_lowercase().starts_with("re:") {
            message.subject.clone()
        } else {
            format!("Re: {}", message.subject)
        };
        let mut references = message.references.clone();
        references.push(message.rfc_id.clone());
        Self {
            to,
            cc: Vec::new(),
            subject,
            body: body.into(),
            in_reply_to: Some(message.rfc_id.clone()),
            references,
            files: Vec::new(),
        }
    }
}
