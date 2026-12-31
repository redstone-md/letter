//! Mail accounts: who the user is, which servers they use, where secrets live.

mod application;
mod domain;
mod infrastructure;

pub use application::credentials::Credentials;
pub use domain::{
    account::{Account, AccountError, AccountId, arrange},
    credential::{Credential, CredentialError, SignIn},
    endpoint::{Endpoint, Security},
    identity::{Identity, IdentityError, OwnAddress},
    passwords::{Passwords, SendingPassword},
    proposals::{AddressProposal, AddressProposals},
    provider::{AppPassword, GuideStep, MailProvider, SignInGuide},
    result_servers::{LearntResults, ResultServerSurvey},
    secret_store::{SecretError, SecretKey, SecretStore},
    stamp::{InvalidShortName, Stamp, StampColor, complete_stamps},
    typed_password::typed_password,
};
pub use infrastructure::{
    account_repository::AccountRepository,
    discovery::ProviderDiscovery,
    oauth::{
        AccessToken, BrowserPages, BrowserSignIn, OAuthProvider, PendingSignIn, Registration,
        Registrations, SignedIn,
    },
    secrets::{keyring::KeyringSecretStore, memory::MemorySecretStore, split::SplitSecretStore},
};
