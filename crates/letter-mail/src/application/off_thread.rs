//! Work that blocks must not hold up the connections of other accounts, which
//! share the threads of the network runtime.

use std::sync::Arc;

use crate::{domain::error::MailError, infrastructure::storage::MailStore};

/// Runs on a blocking worker. Fails only when the program is closing.
pub(crate) async fn off_thread<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, MailError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| MailError::Interrupted)
}

/// Uses the store on a blocking worker, and has it look at its own errors.
pub(crate) async fn with_store<T: Send + 'static>(
    store: &Arc<MailStore>,
    work: impl FnOnce(&MailStore) -> Result<T, MailError> + Send + 'static,
) -> Result<T, MailError> {
    let store = store.clone();
    off_thread(move || {
        let done = work(&store);
        if let Err(error) = &done {
            store.heed(error);
        }
        done
    })
    .await?
}
