use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};

use tokio::sync::Mutex as AsyncMutex;

use super::secret_reader::SecretReader;
use crate::{
    domain::{
        account::{Account, AccountId},
        credential::{Credential, CredentialError, SignIn},
        passwords::SendingPassword,
        secret_store::{SecretError, SecretKey, SecretStore},
    },
    infrastructure::oauth::{AccessToken, BrowserSignIn, SignedIn},
};

type CachedToken = Arc<AsyncMutex<Option<AccessToken>>>;

/// Supplies what each account needs to log in, and renews it in time.
pub struct Credentials {
    secrets: Arc<dyn SecretStore>,
    reader: SecretReader,
    sign_ins: Vec<BrowserSignIn>,
    tokens: Mutex<HashMap<AccountId, CachedToken>>,
}

impl Credentials {
    pub fn new(secrets: Arc<dyn SecretStore>, sign_ins: Vec<BrowserSignIn>) -> Self {
        Self {
            reader: SecretReader::new(secrets.clone()),
            secrets,
            sign_ins,
            tokens: Mutex::default(),
        }
    }

    /// The sign-in page of a service.
    pub fn page(&self, service: SignIn) -> Result<&BrowserSignIn, CredentialError> {
        let mut pages = self.sign_ins.iter();
        pages
            .find(|page| page.service() == service)
            .ok_or(CredentialError::NotRegistered)
    }

    pub async fn of(&self, account: &Account) -> Result<Credential, CredentialError> {
        let key = SecretKey::account(&account.id);
        if account.sign_in == SignIn::Password {
            return Ok(Credential::Password(self.reader.get(&key).await?));
        }
        let cached = self.cached(&account.id);
        // The lock is held during the renewal, so that parallel work on one
        // account waits for it instead of renewing again.
        let mut token = cached.lock().await;
        if let Some(token) = token.as_ref().filter(|token| token.is_fresh()) {
            return Ok(Credential::AccessToken(token.secret.clone()));
        }
        let refresh = match self.reader.get(&key).await {
            Err(SecretError::Missing(_)) => return Err(CredentialError::SignInAgain),
            read => read?,
        };
        let renewed = self.page(account.sign_in)?.renew(&refresh).await?;
        if let Some(refresh) = renewed.refresh {
            self.secrets.set(&key, refresh)?;
        }
        let secret = renewed.access.secret.clone();
        *token = Some(renewed.access);
        Ok(Credential::AccessToken(secret))
    }

    /// The same for the server for sending. It never gets a password that was
    /// not meant for it.
    pub async fn for_sending(&self, account: &Account) -> Result<Credential, CredentialError> {
        match account.sending_password {
            SendingPassword::Same => self.of(account).await,
            SendingPassword::Own => {
                let key = SecretKey::sending(&account.id);
                Ok(Credential::Password(self.reader.get(&key).await?))
            }
            SendingPassword::Unknown => Err(CredentialError::NoSendingPassword),
        }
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
