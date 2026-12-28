//! What the servers of the demo say about their folders.

use std::collections::HashMap;

use letter_accounts::AccountId;
use letter_mail::{FolderRole, RemoteCounts};

use super::{Mail, World, world::UNIVERSITY};

impl World<'_> {
    /// Every folder that could be read is here to the end. Without this the
    /// demo would say of new senders that sent mail is not checked yet.
    pub(super) fn count_folders<'a>(
        &self,
        mails: impl Iterator<Item = &'a Mail>,
    ) -> anyhow::Result<()> {
        let mut counts: HashMap<(&str, FolderRole), RemoteCounts> = HashMap::new();
        let mut uid_next = 1;
        for mail in mails {
            let known = counts.entry((mail.account, mail.role)).or_default();
            known.total += 1;
            known.unseen += u64::from(!mail.seen);
            uid_next += 1;
        }
        let store = &self.services.store;
        for account in self.accounts.iter().filter(|it| it.address != UNIVERSITY) {
            for role in FolderRole::STANDARD {
                let known = counts.remove(&(account.address.as_str(), role));
                let known = RemoteCounts {
                    uid_next,
                    compared_at: Some(self.now),
                    ..known.unwrap_or_default()
                };
                let id = AccountId::from_address(&account.address);
                store.save_remote_counts(store.folder_with_role(&id, role)?.id, &known)?;
            }
        }
        Ok(())
    }
}
