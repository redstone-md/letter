use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};

use tokio::sync::Mutex as AsyncMutex;

use crate::{
    domain::{
        account::{Account, AccountId},
        credential::{Credential, CredentialError, SignIn},
        secret_store::{SecretError, SecretKey, SecretStore},
    },
    infrastructure::oauth::{AccessToken, MicrosoftSignIn, SignedIn},
};

type CachedToken = Arc<AsyncMutex<Option<AccessToken>>>;

/// Supplies what each account needs to log in, and renews it in time.
pub struct Credentials {
    secrets: Arc<dyn SecretStore>,
    microsoft: MicrosoftSignIn,
    tokens: Mutex<HashMap<AccountId, CachedToken>>,
}

impl Credentials {
    pub fn new(secrets: Arc<dyn SecretStore>, microsoft: MicrosoftSignIn) -> Self {
        Self {
            secrets,
            microsoft,
            tokens: Mutex::default(),
        }
    }

    pub fn microsoft(&self) -> &MicrosoftSignIn {
        &self.microsoft
    }

    pub async fn of(&self, account: &Account) -> Result<Credential, CredentialError> {
        let key = SecretKey::account(&account.id);
        if account.sign_in == SignIn::Password {
            return Ok(Credential::Password(self.secrets.get(&key)?));
        }
        let cached = self.cached(&account.id);
        // The lock is held during the renewal, so that parallel work on one
        // account waits for it instead of renewing again.
        let mut token = cached.lock().await;
        if let Some(token) = token.as_ref().filter(|token| token.is_fresh()) {
            return Ok(Credential::AccessToken(token.secret.clone()));
        }
        let refresh = match self.secrets.get(&key) {
            Err(SecretError::Missing(_)) => return Err(CredentialError::SignInAgain),
            read => read?,
        };
        let renewed = self.microsoft.renew(&refresh).await?;
        if let Some(refresh) = renewed.refresh {
            self.secrets.set(&key, refresh)?;
        }
        let secret = renewed.access.secret.clone();
        *token = Some(renewed.access);
        Ok(Credential::AccessToken(secret))
    }

    /// Keeps the result of a sign-in.
    pub async fn accept(&self, id: &AccountId, signed: SignedIn) -> Result<(), CredentialError> {
        self.secrets.set(&SecretKey::account(id), signed.refresh)?;
        *self.cached(id).lock().await = Some(signed.access);
        Ok(())
    }

    /// Drops a token the server refused, so that the next login renews it.
    pub fn forget_token(&self, id: &AccountId) {
        self.tokens
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(id);
    }

    fn cached(&self, id: &AccountId) -> CachedToken {
        let mut tokens = self.tokens.lock().unwrap_or_else(PoisonError::into_inner);
        tokens.entry(id.clone()).or_default().clone()
    }
}
