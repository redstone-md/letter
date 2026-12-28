use letter_accounts::AccountId;
use rusqlite::{Connection, OptionalExtension, Row, params};

use super::{
    MailStore,
    changes::lose,
    rows::{role_code, role_from_code},
};
use crate::domain::{
    error::MailError,
    folder::{FolderId, FolderRole, MailFolder},
};

const FOLDERS: &str = "SELECT f.id, a.address, f.remote_name, f.display_name, f.role, f.unread
    FROM folders f JOIN accounts a ON a.id = f.account";

impl MailStore {
    pub fn save_folder(
        &self,
        account: &AccountId,
        remote_name: &str,
        display_name: &str,
        role: FolderRole,
    ) -> Result<FolderId, MailError> {
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        let account = account_number(&transaction, account)?;
        let id = transaction.query_row(
            "INSERT INTO folders (account, remote_name, display_name, role) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (account, remote_name)
             DO UPDATE SET display_name = excluded.display_name, role = excluded.role
             RETURNING id",
            params![account, remote_name, display_name, role_code(role)],
            |row| row.get(0),
        )?;
        // The messages of a folder share its role, so the newest one tells
        // whether it changed.
        let known: Option<i64> = transaction
            .query_row(
                "SELECT role FROM messages WHERE folder = ?1 ORDER BY id DESC LIMIT 1",
                [id],
                |row| row.get(0),
            )
            .optional()?;
        if known.is_some_and(|known| known != role_code(role)) {
            transaction.execute(
                "UPDATE messages SET role = ?2 WHERE folder = ?1",
                params![id, role_code(role)],
            )?;
        }
        transaction.commit()?;
        Ok(FolderId(id))
    }

    pub fn folders(&self, account: Option<&AccountId>) -> Result<Vec<MailFolder>, MailError> {
        let connection = self.reader();
        let mut statement = connection.prepare_cached(&format!(
            "{FOLDERS} WHERE ?1 IS NULL OR a.address = ?1 ORDER BY f.display_name, f.id"
        ))?;
        let folders = statement
            .query_map([account.map(AccountId::as_str)], folder_from_row)?
            .collect::<Result<_, _>>()?;
        Ok(folders)
    }

    pub fn folder(&self, id: FolderId) -> Result<Option<MailFolder>, MailError> {
        Ok(self
            .reader()
            .prepare_cached(&format!("{FOLDERS} WHERE f.id = ?1"))?
            .query_row([id.0], folder_from_row)
            .optional()?)
    }

    pub fn folder_with_role(
        &self,
        account: &AccountId,
        role: FolderRole,
    ) -> Result<MailFolder, MailError> {
        self.folders(Some(account))?
            .into_iter()
            .find(|folder| folder.role == role)
            .ok_or(MailError::FolderNotFound(role))
    }

    /// Records the folder's UIDVALIDITY. When it changed, every stored UID is
    /// meaningless (RFC 3501, 2.3.1.1) and the folder is emptied for a resync.
    ///
    /// Messages whose place outlives the server stay until they are read again,
    /// so that nothing disappears from the user's view meanwhile.
    ///
    /// What was noted about it goes in the same transaction, or a program that
    /// ends here would take the empty folder for a complete one.
    pub fn renew_uid_validity(&self, folder: FolderId, validity: u32) -> Result<(), MailError> {
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        let known: u32 = transaction.query_row(
            "SELECT uid_validity FROM folders WHERE id = ?1",
            [folder.0],
            |row| row.get(0),
        )?;
        if known != validity {
            let ids: Vec<i64> = transaction
                .prepare("SELECT id FROM messages WHERE folder = ?1 AND uid IS NOT NULL")?
                .query_map([folder.0], |row| row.get(0))?
                .collect::<Result<_, _>>()?;
            for id in ids {
                lose(&transaction, id)?;
            }
            transaction.execute(
                "UPDATE folders SET uid_validity = ?2, remote_total = 0, remote_unseen = 0,
                     uid_next = 0, modseq = 0, compared_at = NULL WHERE id = ?1",
                params![folder.0, validity],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn remove_account(&self, account: &AccountId) -> Result<(), MailError> {
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        // Chats and counts go first, so that no trigger keeps them up to date
        // for every message.
        for table in [
            "chats",
            "place_counts",
            "messages",
            "folders",
            "thread_refs",
        ] {
            transaction.execute(
                &format!(
                    "DELETE FROM {table}
                     WHERE account = (SELECT id FROM accounts WHERE address = ?1)"
                ),
                [account.as_str()],
            )?;
        }
        transaction.execute(
            "DELETE FROM accounts WHERE address = ?1",
            [account.as_str()],
        )?;
        transaction.execute(
            "DELETE FROM senders WHERE id NOT IN (SELECT sender FROM messages)",
            [],
        )?;
        transaction.commit()?;
        Ok(())
    }
}

/// The number of an account; an unknown one gets the next.
pub(super) fn account_number(
    connection: &Connection,
    account: &AccountId,
) -> rusqlite::Result<i64> {
    let find = "SELECT id FROM accounts WHERE address = ?1";
    let known = connection
        .prepare_cached(find)?
        .query_row([account.as_str()], |row| row.get(0))
        .optional()?;
    match known {
        Some(number) => Ok(number),
        None => connection.query_row(
            "INSERT INTO accounts (address) VALUES (?1) RETURNING id",
            [account.as_str()],
            |row| row.get(0),
        ),
    }
}

fn folder_from_row(row: &Row<'_>) -> rusqlite::Result<MailFolder> {
    Ok(MailFolder {
        id: FolderId(row.get(0)?),
        account: AccountId::from_address(&row.get::<_, String>(1)?),
        remote_name: row.get(2)?,
        display_name: row.get(3)?,
        role: role_from_code(row.get(4)?),
        unread: row.get(5)?,
    })
}
