mod guides;
mod known;
mod names;

pub use guides::{GuideStep, SignInGuide};
use known::KNOWN_PROVIDERS;
pub(crate) use known::{GMAIL, MICROSOFT_365, OUTLOOK};
use names::NameForm;

use super::endpoint::{Endpoint, Security};

const IMAP_TLS_PORT: u16 = 993;
const SMTP_TLS_PORT: u16 = 465;

/// Whether a mail service wants a separate password for programs, and the page
/// that creates one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppPassword {
    Never,
    /// Only accounts with two-step sign-in need one.
    WithTwoSteps(&'static str),
    Always(&'static str),
}

/// A mail service with known servers.
#[derive(Debug, PartialEq, Eq)]
pub struct MailProvider {
    pub name: &'static str,
    domains: &'static [&'static str],
    /// Ends of the names of its mail exchanges.
    exchanges: &'static [&'static str],
    imap: &'static str,
    smtp: &'static str,
    smtp_port: u16,
    smtp_security: Security,
    pub app_password: AppPassword,
    /// The forms of the user name that it may take, the likeliest first.
    imap_names: &'static [NameForm],
    smtp_names: &'static [NameForm],
    /// Users of other domains sign in with their address at the service.
    wants_own_login: bool,
    /// The spaces between the groups do not belong to the password.
    shows_password_in_groups: bool,
    /// How to get the password, and what to check when it is refused.
    pub guide: Option<&'static SignInGuide>,
}

impl MailProvider {
    pub fn of_address(address: &str) -> Option<&'static Self> {
        let domain = domain_of(address);
        KNOWN_PROVIDERS
            .iter()
            .find(|provider| provider.domains.contains(&domain.as_str()))
    }

    /// Recognises who hosts a domain by the server that receives its mail.
    pub fn of_exchange(exchange: &str) -> Option<&'static Self> {
        let exchange = exchange.trim_end_matches('.').to_lowercase();
        KNOWN_PROVIDERS.iter().find(|provider| {
            provider.exchanges.iter().any(|end| {
                exchange
                    .strip_suffix(end)
                    .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
            })
        })
    }

    /// Whether users can sign in on Google's page instead of using a password.
    pub fn offers_google(&self) -> bool {
        self == &GMAIL
    }

    /// The servers for receiving and sending, with the likeliest user names of
    /// somebody who signs in with this address.
    pub fn endpoints(&self, login: &str) -> (Endpoint, Endpoint) {
        // Of an address elsewhere, the part before the @ belongs to a stranger.
        let is_foreign = self.hides_login_of(login);
        let first = |forms: &[NameForm]| match forms.first() {
            Some(form) if !is_foreign => form.of(login),
            _ => login,
        };
        let (imap, smtp) = (first(self.imap_names), first(self.smtp_names));
        (
            Endpoint::new(self.imap, IMAP_TLS_PORT, Security::Tls, imap),
            Endpoint::new(self.smtp, self.smtp_port, self.smtp_security, smtp),
        )
    }

    /// The usual names, for domains nothing is known about.
    pub fn guess(address: &str) -> (Endpoint, Endpoint) {
        let domain = domain_of(address);
        let server =
            |kind, port| Endpoint::new(&format!("{kind}.{domain}"), port, Security::Tls, address);
        (server("imap", IMAP_TLS_PORT), server("smtp", SMTP_TLS_PORT))
    }
}

pub(crate) fn domain_of(address: &str) -> String {
    address
        .rsplit_once('@')
        .map_or(address, |(_, domain)| domain)
        .trim()
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_company_domain_is_recognised_by_its_mail_exchange() {
        let name = |exchange| MailProvider::of_exchange(exchange).map(|found| found.name);

        assert_eq!(
            name("63e0f8925dea06a3.mx1.emailprofi.seznam.cz."),
            Some("Seznam Email Profi")
        );
        assert_eq!(name("ASPMX.L.GOOGLE.COM."), Some("Gmail"));
        assert_eq!(
            name("contoso-com.mail.protection.outlook.com."),
            Some("Microsoft 365")
        );
        assert_eq!(name("mx01.mail.icloud.com."), Some("iCloud"));
        assert_eq!(name("mx.notgoogle.com."), None);
    }
}
