//! Reads the key store without letting anybody wait for it for ever.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    thread,
    time::Duration,
};

use secrecy::SecretString;
use tokio::{sync::watch, time::timeout};

use crate::domain::secret_store::{SecretError, SecretKey, SecretStore};

/// A key store that is unlocked answers within a moment. One that is locked
/// may wait for its user for hours.
const PATIENCE: Duration = Duration::from_secs(20);

type Answer = Result<SecretString, SecretError>;
type Reading = watch::Receiver<Option<Answer>>;

pub(super) struct SecretReader {
    store: Arc<dyn SecretStore>,
    /// Questions without an answer yet. Each new one would only add another
    /// window that asks for the password of the key store.
    asked: Mutex<HashMap<SecretKey, Reading>>,
}

impl SecretReader {
    pub fn new(store: Arc<dyn SecretStore>) -> Self {
        Self {
            store,
            asked: Mutex::default(),
        }
    }

    pub async fn get(&self, key: &SecretKey) -> Answer {
        let mut reading = self.ask(key)?;
        let answer = timeout(PATIENCE, reading.wait_for(Option::is_some)).await;
        let answer = match answer {
            Ok(Ok(answer)) => answer.clone(),
            // The thread broke off.
            Ok(Err(_)) => None,
            // It goes on waiting, and the next call finds its answer.
            Err(_) => return Err(SecretError::Locked),
        };
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(key);
        answer.unwrap_or(Err(SecretError::Locked))
    }

    fn ask(&self, key: &SecretKey) -> Result<Reading, SecretError> {
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(reading) = asked.get(key) {
            return Ok(reading.clone());
        }
        let (answer, reading) = watch::channel(None);
        let (store, name) = (self.store.clone(), key.clone());
        // A thread of its own: one of the runtime would keep the program from
        // ending while the key store waits.
        thread::Builder::new()
            .name("key store".into())
            .spawn(move || answer.send_replace(Some(store.get(&name))))
            .map_err(|error| SecretError::Unavailable(error.to_string()))?;
        asked.insert(key.clone(), reading.clone());
        Ok(reading)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    /// Answers as soon as somebody unlocks it.
    struct Locked(Mutex<mpsc::Receiver<()>>);

    impl SecretStore for Locked {
        fn get(&self, _: &SecretKey) -> Answer {
            let unlocked = self.0.lock().expect("a lock").recv();
            unlocked.map_err(|_| SecretError::Locked)?;
            Ok("secret".into())
        }

        fn set(&self, _: &SecretKey, _: SecretString) -> Result<(), SecretError> {
            Ok(())
        }

        fn remove(&self, _: &SecretKey) -> Result<(), SecretError> {
            Ok(())
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_locked_key_store_fails_in_time_and_answers_once_it_is_unlocked() {
        let (unlock, unlocked) = mpsc::channel();
        let reader = SecretReader::new(Arc::new(Locked(Mutex::new(unlocked))));
        let key = SecretKey::module("test");
        for _ in 0..3 {
            let refused = reader.get(&key).await;
            assert!(matches!(refused, Err(SecretError::Locked)));
        }
        // One word is enough, because it was asked only once.
        unlock.send(()).expect("unlocked");
        tokio::time::resume();
        assert!(reader.get(&key).await.is_ok());
    }
}
