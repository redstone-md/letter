//! Mail accounts: who the user is, which servers they use, where secrets live.

mod application;
mod domain;
mod infrastructure;

pub use application::credentials::Credentials;
pub use domain::{
    account::{Account, AccountError, AccountId},
    credential::{Credential, CredentialError, SignIn},
    endpoint::{Endpoint, Security},
    provider::{AppPassword, MailProvider},
    secret_store::{SecretError, SecretKey, SecretStore},
};
pub use infrastructure::{
    account_repository::AccountRepository,
    discovery::ProviderDiscovery,
    oauth::{
        AccessToken, BrowserPages, BrowserSignIn, OAuthProvider, PendingSignIn, Registration,
        SignedIn,
    },
    secrets::{keyring::KeyringSecretStore, memory::MemorySecretStore, split::SplitSecretStore},
};
