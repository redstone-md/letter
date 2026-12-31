use std::sync::Arc;

use anyhow::bail;
use letter_accounts::AccountRepository;
use letter_core::{AppPaths, PortError, TomlFile};
use letter_mail::MailStore;
use letter_modules::{MailMcpServer, ProgramAccess, ProgramRights};
use letter_settings::Settings;
use letter_work::WorkStore;

use super::guests::Guest;

/// Runs `letter mcp`. The user must have allowed it in the settings.
pub fn serve() -> anyhow::Result<()> {
    let paths = AppPaths::discover()?;
    let rights = ChosenRights {
        settings: TomlFile::new(paths.settings_file()),
        accounts: AccountRepository::new(paths.accounts_file()),
    };
    if !rights.settings.load()?.mcp_server {
        bail!(
            "programs may not read mail; in the settings of Letter turn on \"Connected programs: Let programs read mail\" and tick the accounts"
        );
    }
    let store = Arc::new(MailStore::open(&paths.mail_database())?);
    let work = WorkStore::open(&paths.work_database(), &paths.work_copies_dir())?;
    let server = MailMcpServer::with_access(store, rights, Arc::new(work));
    let guest = Guest::enter(paths.data_dir())?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let served = runtime.block_on(async {
        tokio::select! {
            served = server.serve_stdio() => served,
            () = guest.called() => Ok(()),
        }
    });
    // A read from the client cannot be broken off, and would be waited for.
    runtime.shutdown_background();
    Ok(served?)
}

/// Reads the files again for every request, because the window changes them
/// while programs are connected.
struct ChosenRights {
    settings: TomlFile<Settings>,
    accounts: AccountRepository,
}

impl ProgramRights for ChosenRights {
    fn current(&self) -> Result<ProgramAccess, PortError> {
        let settings = self.settings.load().map_err(PortError::unavailable)?;
        if !settings.mcp_server {
            return Ok(ProgramAccess::default());
        }
        let accounts = self.accounts.list().map_err(PortError::unavailable)?;
        let chosen = accounts.into_iter();
        let chosen = chosen.filter(|account| settings.programs.may_read(&account.address));
        Ok(ProgramAccess {
            accounts: chosen.map(|account| account.id).collect(),
            security_mail: settings.programs.security_mail,
        })
    }
}

#[cfg(test)]
mod tests {
    use letter_accounts::Account;

    use super::*;

    #[test]
    fn a_program_that_is_connected_loses_what_is_taken_back() {
        let folder = tempfile::tempdir().expect("a folder");
        let rights = ChosenRights {
            settings: TomlFile::new(folder.path().join("settings.toml")),
            accounts: AccountRepository::new(folder.path().join("accounts.toml")),
        };
        for address in ["me@example.com", "work@example.com"] {
            let account = Account::from_address("Me", address).expect("an account");
            rights.accounts.save(account).expect("saved");
        }
        let allowed = || rights.current().expect("rights").accounts.len();
        let mut settings = Settings {
            mcp_server: true,
            ..Settings::default()
        };
        rights.settings.save(&settings).expect("saved");
        assert_eq!(allowed(), 0, "nothing is chosen at first");

        settings.programs.let_read("work@example.com", true);
        rights.settings.save(&settings).expect("saved");
        assert_eq!(allowed(), 1);

        settings.mcp_server = false;
        rights.settings.save(&settings).expect("saved");
        assert_eq!(allowed(), 0);
    }
}
