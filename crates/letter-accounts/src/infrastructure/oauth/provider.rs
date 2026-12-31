use crate::domain::credential::SignIn;

/// Where users sign in and what Letter asks for.
#[derive(Debug, Clone)]
pub struct OAuthProvider {
    pub service: SignIn,
    pub authorize: String,
    pub token: String,
    pub(super) scopes: &'static [&'static str],
    pub(super) parameters: &'static [(&'static str, &'static str)],
}

/// How Letter is known to a provider. It identifies the program, not the user.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Registration {
    pub client_id: String,
    /// Google issues one to desktop programs too and does not treat it as
    /// confidential. Empty for Microsoft.
    pub client_secret: String,
}

/// The registration to sign in with, and the one from before it. A lasting token
/// is renewed only for the program that it was given to.
#[derive(Debug, Clone, Default)]
pub struct Registrations {
    pub current: Registration,
    pub earlier: Option<Registration>,
}

impl From<Registration> for Registrations {
    fn from(current: Registration) -> Self {
        Self {
            current,
            earlier: None,
        }
    }
}

impl OAuthProvider {
    pub fn microsoft() -> Self {
        // `common` accepts personal, work and school accounts.
        let page = |name| format!("https://login.microsoftonline.com/common/oauth2/v2.0/{name}");
        Self {
            service: SignIn::Microsoft,
            authorize: page("authorize"),
            token: page("token"),
            scopes: &[
                "https://outlook.office.com/IMAP.AccessAsUser.All",
                "https://outlook.office.com/SMTP.Send",
                "offline_access",
                "openid",
                "profile",
            ],
            parameters: &[],
        }
    }

    pub fn google() -> Self {
        Self {
            service: SignIn::Google,
            authorize: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token: "https://oauth2.googleapis.com/token".into(),
            scopes: &["https://mail.google.com/", "openid", "email", "profile"],
            // Without a new consent Google leaves out the refresh token when the
            // user has signed in before.
            parameters: &[("access_type", "offline"), ("prompt", "consent")],
        }
    }
}
