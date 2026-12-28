use letter_attention::PortError;
use letter_core::StorageError;
use letter_mail::MailError;
use letter_work::WorkError;
use thiserror::Error;

/// Why the work on places and cases stopped. What was written stays, and the
/// rest is made up for later.
#[derive(Debug, Error)]
pub enum Fault {
    #[error(transparent)]
    Mail(#[from] MailError),
    #[error(transparent)]
    Port(#[from] PortError),
    #[error(transparent)]
    Work(#[from] WorkError),
    #[error(transparent)]
    Storage(#[from] StorageError),
}
