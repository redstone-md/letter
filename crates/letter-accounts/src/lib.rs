//! Mail accounts: who the user is, which servers they use, where secrets live.

mod application;
mod domain;
mod infrastructure;

pub use application::credentials::Credentials;
pub use domain::{
    account::{Account, AccountError, AccountId},
    credential::{Credential, CredentialError, SignIn},
    endpoint::{Endpoint, Security},
    preset::ProviderPreset,
    secret_store::{SecretError, SecretKey, SecretStore},
};
pub use infrastructure::{
    account_repository::AccountRepository,
    oauth::{AccessToken, BrowserPages, MicrosoftSignIn, PendingSignIn, Provider, SignedIn},
    secrets::{keyring::KeyringSecretStore, memory::MemorySecretStore, split::SplitSecretStore},
};
