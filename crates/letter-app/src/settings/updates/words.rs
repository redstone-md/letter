use letter_updates::{SourceError, UpdateError};
use rust_i18n::t;

/// Technical details are in the log only.
pub fn fault_words(fault: &UpdateError) -> String {
    match fault {
        UpdateError::NotSigned
        | UpdateError::Changed { .. }
        | UpdateError::Unreadable(_)
        | UpdateError::TooLarge { .. }
        | UpdateError::InvalidKey(_) => t!("updates.fault.not_a_release"),
        UpdateError::Older { .. } => t!("updates.fault.older"),
        UpdateError::Expired { .. } | UpdateError::FromTheFuture { .. } => {
            t!("updates.fault.clock")
        }
        UpdateError::OtherSystem { version, .. } => {
            t!("updates.fault.other_system", version = version)
        }
        UpdateError::UnknownFormat(_) => t!("updates.fault.unknown_format"),
        UpdateError::Incomplete { .. } => t!("updates.fault.incomplete"),
        UpdateError::State(error) => {
            t!("updates.fault.disk", path = error.path().display())
        }
        UpdateError::Disk { path, .. } => t!("updates.fault.disk", path = path.display()),
        UpdateError::Source(SourceError::Unreachable(_)) => t!("updates.fault.unreachable"),
        UpdateError::Source(_) => t!("updates.fault.server"),
    }
    .into_owned()
}
