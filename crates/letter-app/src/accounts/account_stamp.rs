use letter_accounts::{Account, AccountId};

use crate::{session::Session, shared::ui::Stamp};

/// The stamp of an account, struck out while its mailbox is not read.
pub fn account_stamp(session: &Session, id: &AccountId, size: f32) -> Option<Stamp> {
    let account = session.account(id)?;
    let others = session.accounts.iter().filter(|other| other.id != *id);
    let others: Vec<_> = others.map(|other| &other.stamp).collect();
    let stamp = Stamp::new(&account.stamp, size).beside(&others);
    Some(stamp.struck(!session.health.is_read(id)))
}

/// `ops@northwind` for ops@northwind.example, as long as that tells it from the
/// others.
pub fn short_address(account: &Account, all: &[Account]) -> String {
    let own = shortened(&account.address);
    let others = all.iter().filter(|other| other.id != account.id);
    let is_unique = others
        .map(|other| shortened(&other.address))
        .all(|it| it != own);
    if is_unique {
        own
    } else {
        account.address.clone()
    }
}

fn shortened(address: &str) -> String {
    let (name, domain) = address.split_once('@').unwrap_or((address, ""));
    match domain.split('.').next().filter(|label| !label.is_empty()) {
        Some(label) => format!("{name}@{label}"),
        None => name.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_address_still_tells_the_mailbox() {
        let new = |address| Account::from_address("", address).expect("an account");
        let all = ["ops@northwind.example", "eva@mail.example", "eva@mail.test"].map(new);
        assert_eq!(short_address(&all[0], &all), "ops@northwind");
        assert_eq!(short_address(&all[1], &all), "eva@mail.example");
    }
}
