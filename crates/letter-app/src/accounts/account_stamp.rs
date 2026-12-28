use letter_accounts::AccountId;

use crate::{session::Session, shared::ui::Stamp};

/// The stamp of an account, struck out while its mailbox is not read.
pub fn account_stamp(session: &Session, id: &AccountId, size: f32) -> Option<Stamp> {
    let account = session.account(id)?;
    let others = session.accounts.iter().filter(|other| other.id != *id);
    let others: Vec<_> = others.map(|other| &other.stamp).collect();
    let stamp = Stamp::new(&account.stamp, size).beside(&others);
    Some(stamp.struck(!session.health.is_read(id)))
}
