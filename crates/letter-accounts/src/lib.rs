//! Mail accounts: who the user is, which servers they use, where secrets live.

mod domain;
mod infrastructure;

pub use domain::{
    account::{Account, AccountError, AccountId},
    endpoint::{Endpoint, Security},
    preset::ProviderPreset,
    secret_store::{SecretError, SecretKey, SecretStore},
};
pub use infrastructure::{
    account_repository::AccountRepository, keyring_store::KeyringSecretStore,
    memory_store::MemorySecretStore,
};
