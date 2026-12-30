//! Why an export, an import or a copy failed, in the language of the user.

use letter_work::TransferError;
use rust_i18n::t;

use crate::{session::data::DataFault, shared::errors::describe};

/// Technical details are in the log only.
pub fn fault_words(fault: &DataFault) -> String {
    let fault = match fault {
        DataFault::Transfer(fault) => fault,
        DataFault::Secret(error) => {
            // `describe` knows the words for a key store.
            let reason = match error {
                letter_accounts::SecretError::Locked => {
                    describe(&letter_accounts::SecretError::Locked.into())
                }
                other => t!("error.keychain", reason = other).into_owned(),
            };
            return t!("data.fault.secrets", reason = reason).into_owned();
        }
    };
    if fault.is_disk_full() {
        return t!("data.fault.disk_full").into_owned();
    }
    match fault {
        TransferError::NotAnExport => t!("data.fault.not_an_export"),
        TransferError::NewerProgram { needed } => t!("data.fault.newer", needed = needed),
        TransferError::Damaged(_) => t!("data.fault.damaged"),
        TransferError::TooLarge => t!("data.fault.too_large"),
        TransferError::Unreadable(_) => t!("data.fault.unreadable"),
        TransferError::NoFolder(path) => t!("data.fault.no_folder", path = path.display()),
        TransferError::Files(_) | TransferError::Storage(_) | TransferError::Work(_) => {
            t!("data.fault.files")
        }
    }
    .into_owned()
}
