use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use oauth2::ExtraTokenFields;
use serde::{Deserialize, Serialize};

use crate::domain::{
    credential::SignIn,
    provider::{GMAIL, MICROSOFT_365, MailProvider, OUTLOOK},
};

/// Every personal Microsoft account belongs to this tenant.
const PERSONAL_TENANT: &str = "9188040d-6c67-4c5b-b112-36a304b66dad";

/// The part of a token response that OAuth itself does not define.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct IdentityFields {
    #[serde(default)]
    id_token: Option<String>,
}

impl ExtraTokenFields for IdentityFields {}

/// Who has signed in.
#[derive(Debug, Default, Deserialize)]
pub struct Claims {
    /// Set by Microsoft.
    #[serde(default)]
    preferred_username: String,
    #[serde(default)]
    email: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    tid: String,
}

impl IdentityFields {
    /// The signature is not checked: the token came straight from the provider
    /// over TLS, which OpenID Connect accepts as proof (Core 3.1.3.7).
    pub fn claims(&self) -> Option<Claims> {
        let payload = self.id_token.as_ref()?.split('.').nth(1)?;
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload).ok()?).ok()
    }
}

impl Claims {
    /// The name the mail server knows the user by.
    pub fn username(&self) -> String {
        let names = [&self.preferred_username, &self.email];
        let known = names.into_iter().find(|name| !name.is_empty());
        known.cloned().unwrap_or_default()
    }

    /// The service whose servers hold the mailbox.
    pub fn mail_provider(&self, service: SignIn) -> &'static MailProvider {
        match service {
            SignIn::Google => &GMAIL,
            _ if self.tid == PERSONAL_TENANT => &OUTLOOK,
            _ => &MICROSOFT_365,
        }
    }
}
