use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// What `letter mcp` hands to AI programs. Nothing is chosen at first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct ProgramSettings {
    /// Main addresses of the accounts that programs may read, lowercase.
    pub accounts: BTreeSet<String>,
    /// Also mail with codes and about sign-ins.
    pub security_mail: bool,
}

impl ProgramSettings {
    /// Whether programs may read the account with this main address.
    pub fn may_read(&self, address: &str) -> bool {
        let address = key(address);
        self.accounts.iter().any(|known| key(known) == address)
    }

    /// Call it with `false` as well when an account is removed, so that it is
    /// not open to programs when it comes back.
    pub fn let_read(&mut self, address: &str, is_allowed: bool) {
        let address = key(address);
        // A file that was edited by hand may hold it in another spelling.
        self.accounts.retain(|known| key(known) != address);
        if is_allowed {
            self.accounts.insert(address);
        }
    }
}

fn key(address: &str) -> String {
    address.trim().to_lowercase()
}

#[cfg(test)]
mod tests {
    use crate::Settings;

    #[test]
    fn programs_read_only_what_was_ticked() {
        let mut settings: Settings = toml::from_str("mcp-server = true").unwrap();
        assert!(!settings.programs.may_read("me@example.com"));
        assert!(!settings.programs.security_mail);

        settings.programs.let_read("Me@Example.com", true);
        settings.programs.let_read("work@example.com", true);
        settings.programs.let_read("WORK@example.com", false);
        let text = toml::to_string(&settings).unwrap();
        let stored: Settings = toml::from_str(&text).unwrap();
        assert!(stored.programs.may_read("me@example.com"));
        assert!(!stored.programs.may_read("work@example.com"));
    }

    #[test]
    fn a_tick_written_by_hand_can_be_taken_back() {
        let text = "[programs]\naccounts = [\" Me@Example.com\"]";
        let mut settings: Settings = toml::from_str(text).unwrap();
        assert!(settings.programs.may_read("me@example.com"));

        settings.programs.let_read("me@example.com", false);
        assert!(settings.programs.accounts.is_empty());
    }
}
