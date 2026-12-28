use letter_accounts::AccountId;

use crate::{session::Session, shared::ui::Stamp};

/// The stamp of an account, struck out while its mailbox is not read.
pub fn account_stamp(session: &Session, id: &AccountId, size: f32) -> Option<Stamp> {
    let account = session.account(id)?;
    Some(Stamp::new(&account.stamp, size).struck(!session.health.is_read(id)))
}
