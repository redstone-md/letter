//! The user names under which a mailbox may be known to its servers.

use super::{MailProvider, domain_of};
use crate::domain::{account::Account, endpoint::Endpoint};

/// Services lock an account after a few refused logins.
const MOST_TRIES: usize = 2;

/// What a service takes for the user name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NameForm {
    /// The whole address.
    Address,
    /// What stands before the @.
    LocalPart,
}

impl NameForm {
    pub fn of(self, login: &str) -> &str {
        match self {
            Self::Address => login,
            Self::LocalPart => login.split('@').next().unwrap_or(login),
        }
    }
}

impl MailProvider {
    /// The service behind an account: by its address, or by its server.
    pub fn of_account(account: &Account) -> Option<&'static Self> {
        Self::of_address(&account.address).or_else(|| Self::of_server(&account.imap.host))
    }

    pub fn of_server(host: &str) -> Option<&'static Self> {
        // The older name of the same server.
        let is_old = host.eq_ignore_ascii_case("imap.googlemail.com");
        let host = if is_old { super::GMAIL.imap } else { host };
        let mut known = super::KNOWN_PROVIDERS.iter();
        known.find(|provider| provider.imap.eq_ignore_ascii_case(host))
    }

    /// Whether this address does not tell with which one its user signs in.
    pub fn hides_login_of(&self, address: &str) -> bool {
        self.wants_own_login && !self.is_at_home(address)
    }

    /// The address to sign in with, also when only its name was typed.
    pub fn complete_login(&self, text: &str) -> String {
        let text = text.trim();
        match self.domains.first() {
            Some(domain) if !text.is_empty() && !text.contains('@') => format!("{text}@{domain}"),
            _ => text.to_owned(),
        }
    }

    pub(crate) fn shows_password_in_groups(&self) -> bool {
        self.shows_password_in_groups
    }

    /// Whether the address is one of the service itself.
    fn is_at_home(&self, address: &str) -> bool {
        self.domains.contains(&domain_of(address).as_str())
    }

    /// The address with which the user of an account signs in, if it is known.
    pub fn login_of(&self, account: &Account) -> Option<String> {
        let names = [&account.imap.username, &account.smtp.username];
        let is_login = |name: &str| name.contains('@') && !self.hides_login_of(name);
        let address = Some(&account.address);
        let mut known = names.into_iter().chain(address);
        known.find(|name| is_login(name)).cloned()
    }
}

impl Account {
    /// Under which names to try the server for receiving, one after the other,
    /// each only when the one before was refused.
    pub fn imap_names(&self) -> Vec<String> {
        self.names(&self.imap, |provider| provider.imap_names)
    }

    /// The same for sending.
    pub fn smtp_names(&self) -> Vec<String> {
        self.names(&self.smtp, |provider| provider.smtp_names)
    }

    fn names(
        &self,
        server: &Endpoint,
        forms: impl Fn(&MailProvider) -> &'static [NameForm],
    ) -> Vec<String> {
        // What was chosen, brought along or worked before goes first.
        let mut names = vec![server.username.clone()];
        let known = MailProvider::of_account(self);
        if let Some((provider, login)) = known.and_then(|it| Some((it, it.login_of(self)?))) {
            for form in forms(provider) {
                let name = form.of(&login);
                if !names.iter().any(|known| known.eq_ignore_ascii_case(name)) {
                    names.push(name.to_owned());
                }
            }
        }
        names.truncate(MOST_TRIES);
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icloud_is_asked_with_the_name_first_and_then_with_the_address() {
        let ann = Account::from_address("Ann", "ann@icloud.com").expect("an account");

        assert_eq!(ann.imap_names(), ["ann", "ann@icloud.com"]);
        assert_eq!(ann.smtp_names(), ["ann@icloud.com"]);
    }

    #[test]
    fn an_own_domain_at_icloud_signs_in_with_the_address_there() {
        let icloud = MailProvider::of_exchange("mx01.mail.icloud.com").expect("iCloud");
        assert!(icloud.hides_login_of("ann@firm.example"));
        let with = |login: &str| {
            let (imap, smtp) = icloud.endpoints(&icloud.complete_login(login));
            Account::new("Ann", "ann@firm.example", imap, smtp).expect("an account")
        };

        let ann = with("ann.home");
        assert_eq!(ann.imap_names(), ["ann.home", "ann.home@icloud.com"]);
        assert_eq!(ann.smtp_names(), ["ann.home@icloud.com"]);

        // The name alone may be that of a stranger.
        assert_eq!(with("ann@firm.example").imap_names(), ["ann@firm.example"]);
    }

    #[test]
    fn a_name_from_another_program_goes_first() {
        let mut ann = Account::from_address("Ann", "ann@icloud.com").expect("an account");
        ann.imap.username = "ann@icloud.com".into();
        ann.smtp.username = "ann".into();

        assert_eq!(ann.imap_names(), ["ann@icloud.com", "ann"]);
        assert_eq!(ann.smtp_names(), ["ann", "ann@icloud.com"]);
    }
}
