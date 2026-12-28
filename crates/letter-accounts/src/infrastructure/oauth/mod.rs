//! Sign-in on the provider's own page (OAuth 2.0 with PKCE, RFC 8252).

mod callback;
mod claims;
mod microsoft;
mod tokens;

pub use callback::BrowserPages;
pub use microsoft::{MicrosoftSignIn, PendingSignIn, Provider};
pub use tokens::{AccessToken, SignedIn};
