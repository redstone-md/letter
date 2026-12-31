//! Sign-in on the provider's own page (OAuth 2.0 with PKCE, RFC 8252).

mod browser_sign_in;
mod callback;
mod claims;
mod provider;
mod refusal;
mod tokens;

pub use browser_sign_in::{BrowserSignIn, PendingSignIn};
pub use callback::BrowserPages;
pub use provider::{OAuthProvider, Registration, Registrations};
pub use tokens::{AccessToken, SignedIn};
