use async_trait::async_trait;
use letter_mail::Message;
use serde::Serialize;

use super::{
    error::ModuleError,
    manifest::{ModuleAction, ModuleManifest, Permission},
};

/// The part of a message that a module is allowed to see.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ModuleInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
}

impl ModuleInput {
    pub fn permitted(message: &Message, manifest: &ModuleManifest) -> Self {
        let mut input = Self::default();
        if manifest.allows(Permission::ReadHeaders) {
            input.from = Some(format!("{} <{}>", message.from.name, message.from.email));
            input.subject = Some(message.subject.clone());
            input.date = Some(message.sent_at.to_rfc3339());
        }
        if manifest.allows(Permission::ReadBody) {
            input.body = Some(message.body.clone());
        }
        input
    }
}

/// Something that adds actions to messages.
#[async_trait]
pub trait Module: Send + Sync {
    fn manifest(&self) -> &ModuleManifest;

    /// Runs one action and returns its text.
    async fn run(&self, action: &ModuleAction, input: ModuleInput) -> Result<String, ModuleError>;
}
