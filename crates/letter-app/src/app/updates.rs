//! Whom this Letter may ask for a newer version of itself.

use std::sync::Arc;

use letter_core::AppPaths;
use letter_settings::Settings;
use letter_updates::{
    HttpSource, Platform, Setup, SystemClock, TrustedKeys, UpdateAddress, Updates, Version,
};

/// Exists only when the program was built with a key and somebody named an
/// address. Without either nobody is asked, and nothing speaks of updates.
pub struct Updater {
    pub address: UpdateAddress,
    pub updates: Arc<Updates>,
}

impl Updater {
    pub fn of(paths: &AppPaths, settings: &Settings) -> Option<Self> {
        let address = settings.updates.address.as_deref()?;
        let updater = Self::build(paths, address);
        updater.unwrap_or_else(|error| {
            tracing::error!(%error, "nobody is asked for updates");
            None
        })
    }

    fn build(paths: &AppPaths, address: &str) -> anyhow::Result<Option<Self>> {
        let Some(keys) = TrustedKeys::built_in()? else {
            return Ok(None);
        };
        let address: UpdateAddress = address.parse()?;
        let updates = Updates::new(Setup {
            source: Arc::new(HttpSource::new(address.clone())?),
            clock: Arc::new(SystemClock),
            keys,
            running: Version::parse(env!("CARGO_PKG_VERSION"))?,
            platform: Platform::current(),
            folder: paths.updates_dir(),
        });
        Ok(Some(Self {
            address,
            updates: Arc::new(updates),
        }))
    }
}
