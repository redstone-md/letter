use secrecy::{ExposeSecret, SecretString};

use crate::domain::secret_store::{SecretError, SecretKey, SecretStore};

/// Starts the entry that stands for a divided secret. No password holds it.
const DIVIDED: &str = "\u{1}parts:";

/// Divides secrets that are too long for the store below. Windows keeps at most
/// 2560 bytes in one entry, and tokens of work accounts are longer.
#[derive(Debug)]
pub struct SplitSecretStore<S> {
    inner: S,
    longest: usize,
}

impl<S: SecretStore> SplitSecretStore<S> {
    /// `longest` is the number of characters that fit into one entry.
    pub fn new(inner: S, longest: usize) -> Self {
        Self { inner, longest }
    }

    /// How many further entries belong to this one.
    fn parts(&self, key: &SecretKey) -> Result<usize, SecretError> {
        match self.inner.get(key) {
            Ok(entry) => Ok(parts_in(&entry)),
            Err(SecretError::Missing(_)) => Ok(0),
            Err(error) => Err(error),
        }
    }

    fn remove_parts(&self, key: &SecretKey, parts: usize) -> Result<(), SecretError> {
        (0..parts).try_for_each(|index| self.inner.remove(&key.part(index)))
    }
}

impl<S: SecretStore> SecretStore for SplitSecretStore<S> {
    fn get(&self, key: &SecretKey) -> Result<SecretString, SecretError> {
        let entry = self.inner.get(key)?;
        let parts = parts_in(&entry);
        if parts == 0 {
            return Ok(entry);
        }
        let mut secret = String::new();
        for index in 0..parts {
            secret.push_str(self.inner.get(&key.part(index))?.expose_secret());
        }
        Ok(secret.into())
    }

    fn set(&self, key: &SecretKey, secret: SecretString) -> Result<(), SecretError> {
        let before = self.parts(key)?;
        let letters: Vec<char> = secret.expose_secret().chars().collect();
        if letters.len() <= self.longest {
            self.inner.set(key, secret)?;
            return self.remove_parts(key, before);
        }
        let parts = letters.chunks(self.longest);
        let count = parts.len();
        for (index, part) in parts.enumerate() {
            let part = part.iter().collect::<String>();
            self.inner.set(&key.part(index), part.into())?;
        }
        self.inner.set(key, format!("{DIVIDED}{count}").into())?;
        (count..before).try_for_each(|index| self.inner.remove(&key.part(index)))
    }

    fn remove(&self, key: &SecretKey) -> Result<(), SecretError> {
        self.remove_parts(key, self.parts(key)?)?;
        self.inner.remove(key)
    }
}

fn parts_in(entry: &SecretString) -> usize {
    entry
        .expose_secret()
        .strip_prefix(DIVIDED)
        .and_then(|count| count.parse().ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AccountId, MemorySecretStore};

    #[test]
    fn a_long_token_survives_and_leaves_nothing_behind() {
        let store = SplitSecretStore::new(MemorySecretStore::default(), 4);
        let key = SecretKey::account(&AccountId::from_address("ann@example.com"));
        let read = || {
            store
                .get(&key)
                .map(|secret| secret.expose_secret().to_owned())
        };

        for secret in ["a long token", "shorter", "tiny"] {
            store.set(&key, secret.into()).expect("a saved secret");
            assert_eq!(read().expect("a secret"), secret);
        }

        assert!(store.inner.get(&key.part(0)).is_err());
        store.set(&key, "a long token".into()).expect("a secret");
        store.remove(&key).expect("a removal");
        assert!(read().is_err());
        assert!(store.inner.get(&key.part(2)).is_err());
    }
}
