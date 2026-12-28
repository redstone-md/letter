//! Folders into which mail can go.

use letter_accounts::AccountId;
use letter_mail::{FolderRole, MailChange, MailFolder};
use rust_i18n::t;

use crate::shared::ui::IconName;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub name: String,
    pub change: MailChange,
    pub icon: IconName,
}

/// Folders that every one of these accounts has. Those with a role go by it,
/// because each server names them in its own way. `from` is where the mail is.
pub fn targets(
    folders: &[MailFolder],
    accounts: &[AccountId],
    from: Option<FolderRole>,
) -> Vec<Target> {
    let of_role = [
        (FolderRole::Inbox, IconName::Inbox),
        (FolderRole::Archive, IconName::Archive),
        (FolderRole::Trash, IconName::Trash),
    ];
    let mut targets: Vec<_> = of_role
        .into_iter()
        .filter(|(role, _)| Some(*role) != from)
        .map(|(role, icon)| Target {
            name: t!(format!("folder.{}", role.as_str())).into_owned(),
            change: MailChange::Move(role),
            icon,
        })
        .collect();
    let own = |account: &AccountId| {
        let account = account.clone();
        folders
            .iter()
            .filter(move |folder| folder.role == FolderRole::Other && folder.account == account)
    };
    let Some((first, others)) = accounts.split_first() else {
        return targets;
    };
    let shared = own(first).filter(|folder| {
        let mut others = others.iter();
        others.all(|other| own(other).any(|same| same.remote_name == folder.remote_name))
    });
    targets.extend(shared.map(|folder| Target {
        name: folder.display_name.clone(),
        change: MailChange::MoveTo(folder.remote_name.clone()),
        icon: IconName::Folder,
    }));
    targets
}

#[cfg(test)]
mod tests {
    use letter_mail::FolderId;

    use super::*;

    #[test]
    fn only_folders_that_all_accounts_have_can_take_their_mail() {
        let accounts = ["ops@example.com", "me@example.org"].map(AccountId::from_address);
        let folder = |account: usize, name: &str| MailFolder {
            id: FolderId(0),
            account: accounts[account].clone(),
            remote_name: name.into(),
            display_name: name.into(),
            role: FolderRole::Other,
            unread: 0,
        };
        let folders = [folder(0, "Bills"), folder(0, "Trips"), folder(1, "Trips")];
        let names = |accounts: &[AccountId]| {
            let targets = targets(&folders, accounts, Some(FolderRole::Inbox)).into_iter();
            targets.skip(2).map(|it| it.name).collect::<Vec<_>>()
        };
        assert_eq!(names(&accounts[..1]), ["Bills", "Trips"]);
        assert_eq!(names(&accounts), ["Trips"]);
        assert!(names(&[]).is_empty());
    }
}
