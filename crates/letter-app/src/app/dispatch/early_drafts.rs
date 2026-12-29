//! Brings what the first composer kept among the other drafts, once.

use std::{fs, path::PathBuf};

use letter_accounts::Account;
use letter_core::Address;
use letter_mail::{Draft, DraftFile, DraftFileRole, MailError};
use letter_work::EarlyFields;

use super::Dispatch;

impl Dispatch {
    /// Without an account they wait for one.
    pub fn adopt_early_drafts(&self, accounts: &[Account]) -> Result<(), MailError> {
        let Some(first) = accounts.first() else {
            return Ok(());
        };
        for early in self.work.early_drafts()? {
            let fields = early.fields;
            let is_own = |account: &&Account| account.identity_of(&fields.from).is_some();
            let account = accounts.iter().find(is_own).unwrap_or(first);
            let files = files_of(&fields);
            let draft = draft_of(fields, account);
            let id = self
                .drafts
                .create(early.changed_at, &account.id, None, &draft)?;
            if !files.is_empty() {
                self.drafts.save_files(id, early.changed_at, &files)?;
            }
            self.drafts.close(id);
            self.work.forget_early_draft(early.id)?;
        }
        Ok(())
    }
}

fn draft_of(fields: EarlyFields, account: &Account) -> Draft {
    let is_main = account.address.eq_ignore_ascii_case(&fields.from);
    let from = account.identity_of(&fields.from).filter(|_| !is_main);
    Draft {
        from: from.map(|own| Address::new(&own.name, &own.email)),
        to: Address::parse_list(&fields.to),
        cc: Address::parse_list(&fields.cc),
        subject: fields.subject,
        body: fields.body,
        ..Draft::default()
    }
}

fn files_of(fields: &EarlyFields) -> Vec<DraftFile> {
    let read = |path: &PathBuf| match fs::read(path) {
        Ok(data) => Some(DraftFile {
            role: DraftFileRole::Attached,
            name: path.file_name()?.to_string_lossy().into_owned(),
            data,
        }),
        Err(error) => {
            tracing::warn!(%error, "a file of an early draft is not there any more");
            None
        }
    };
    fields.files.iter().filter_map(read).collect()
}
