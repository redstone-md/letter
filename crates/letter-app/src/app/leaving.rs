//! What a setup program asks for: that everything of Letter ends, and that its
//! passwords leave the computer. The program for Windows calls both.

use std::time::Duration;

use anyhow::bail;
use letter_accounts::{
    AccountRepository, KeyringSecretStore, SecretKey, SecretStore, SplitSecretStore,
};
use letter_core::AppPaths;

use super::{
    guests::see_off,
    presence::instance::{Parting, end_owner},
    services::AI_MODULE,
};

/// Longer than Letter itself waits for letters on their way.
const PATIENCE: Duration = Duration::from_secs(90);

/// Those that serve other programs have nothing to finish.
const GUESTS: Duration = Duration::from_secs(10);

/// Runs `letter quit`. The word that it prints is for programs.
pub fn quit() -> anyhow::Result<()> {
    let paths = AppPaths::discover()?;
    let word = match end_owner(paths.data_dir(), PATIENCE)? {
        Parting::Absent => "absent",
        Parting::Ended => "ended",
        Parting::Stays => bail!("Letter still runs; look at its window"),
    };
    // Letter first: where it stays, nobody has to leave.
    see_off(paths.data_dir(), GUESTS)?;
    println!("{word}");
    Ok(())
}

/// Runs `letter forget-passwords`.
pub fn forget_passwords() -> anyhow::Result<()> {
    let paths = AppPaths::discover()?;
    let accounts = AccountRepository::new(paths.accounts_file()).list()?;
    let secrets = SplitSecretStore::new(KeyringSecretStore, KeyringSecretStore::LONGEST);
    let accounts = accounts
        .iter()
        .flat_map(|account| SecretKey::all_of(&account.id));
    for key in accounts.chain([SecretKey::module(AI_MODULE)]) {
        secrets.remove(&key)?;
    }
    Ok(())
}
