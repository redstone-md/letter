use std::collections::HashSet;

use letter_accounts::AccountId;

/// What is known about the mailboxes themselves.
#[derive(Default)]
pub struct HealthState {
    /// Accounts that are being read right now.
    pub syncing: HashSet<AccountId>,
}
