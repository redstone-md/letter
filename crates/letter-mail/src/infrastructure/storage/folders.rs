use letter_accounts::AccountId;
use rusqlite::{OptionalExtension, Row, params};

use super::MailStore;
use crate::domain::{
    error::MailError,
    folder::{FolderId, FolderRole, MailFolder},
};

const FOLDER_COLUMNS: &str = "f.id, f.account, f.remote_name, f.display_name, f.role,
    (SELECT COUNT(*) FROM messages m WHERE m.folder = f.id AND m.seen = 0)";

impl MailStore {
    pub fn save_folder(
        &self,
        account: &AccountId,
        remote_name: &str,
        display_name: &str,
        role: FolderRole,
    ) -> Result<FolderId, MailError> {
        let id = self.connection().query_row(
            "INSERT INTO folders (account, remote_name, display_name, role) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (account, remote_name)
             DO UPDATE SET display_name = excluded.display_name, role = excluded.role
             RETURNING id",
            params![account.as_str(), remote_name, display_name, role.as_str()],
            |row| row.get(0),
        )?;
        Ok(FolderId(id))
    }

    pub fn folders(&self, account: Option<&AccountId>) -> Result<Vec<MailFolder>, MailError> {
        let connection = self.connection();
        let mut statement = connection.prepare_cached(&format!(
            "SELECT {FOLDER_COLUMNS} FROM folders f
             WHERE ?1 IS NULL OR f.account = ?1 ORDER BY f.display_name"
        ))?;
        let folders = statement
            .query_map([account.map(AccountId::as_str)], folder_from_row)?
            .collect::<Result<_, _>>()?;
        Ok(folders)
    }

    pub fn folder(&self, id: FolderId) -> Result<Option<MailFolder>, MailError> {
        let sql = format!("SELECT {FOLDER_COLUMNS} FROM folders f WHERE f.id = ?1");
        let connection = self.connection();
        Ok(connection
            .query_row(&sql, [id.0], folder_from_row)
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
    pub fn renew_uid_validity(&self, folder: FolderId, validity: u32) -> Result<(), MailError> {
        let mut connection = self.connection();
        let transaction = connection.transaction()?;
        let known: u32 = transaction.query_row(
            "SELECT uid_validity FROM folders WHERE id = ?1",
            [folder.0],
            |row| row.get(0),
        )?;
        if known != validity {
            transaction.execute(
                "DELETE FROM messages WHERE folder = ?1 AND uid IS NOT NULL",
                [folder.0],
            )?;
            transaction.execute(
                "UPDATE folders SET uid_validity = ?2 WHERE id = ?1",
                params![folder.0, validity],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn remove_account(&self, account: &AccountId) -> Result<(), MailError> {
        // Messages go first: cascades would skip the full-text triggers.
        let mut connection = self.connection();
        let transaction = connection.transaction()?;
        for table in ["messages", "folders"] {
            transaction.execute(
                &format!("DELETE FROM {table} WHERE account = ?1"),
                [account.as_str()],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }
}

fn folder_from_row(row: &Row<'_>) -> rusqlite::Result<MailFolder> {
    Ok(MailFolder {
        id: FolderId(row.get(0)?),
        account: AccountId::from_address(&row.get::<_, String>(1)?),
        remote_name: row.get(2)?,
        display_name: row.get(3)?,
        role: FolderRole::from_key(&row.get::<_, String>(4)?),
        unread: row.get(5)?,
    })
}
