use std::sync::Arc;

use anyhow::bail;
use letter_core::{AppPaths, TomlFile};
use letter_mail::MailStore;
use letter_modules::MailMcpServer;
use letter_settings::Settings;

/// Runs `letter mcp`. The user must have allowed it in the settings.
pub fn serve() -> anyhow::Result<()> {
    let paths = AppPaths::discover()?;
    let settings: Settings = TomlFile::new(paths.settings_file()).load()?;
    if !settings.mcp_server {
        bail!("mail access for AI clients is off; turn it on in Letter's settings");
    }
    let store = Arc::new(MailStore::open(&paths.mail_database())?);
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(MailMcpServer::new(store).serve_stdio())?;
    Ok(())
}
