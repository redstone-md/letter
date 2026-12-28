use super::endpoint::{Endpoint, Security};

/// Server settings guessed from the domain of an address.
#[derive(Debug, Clone)]
pub struct ProviderPreset {
    pub imap: Endpoint,
    pub smtp: Endpoint,
}

struct KnownProvider {
    domains: &'static [&'static str],
    imap: &'static str,
    smtp: &'static str,
    smtp_port: u16,
    smtp_security: Security,
}

const KNOWN_PROVIDERS: &[KnownProvider] = &[
    KnownProvider {
        domains: &["gmail.com", "googlemail.com"],
        imap: "imap.gmail.com",
        smtp: "smtp.gmail.com",
        smtp_port: 465,
        smtp_security: Security::Tls,
    },
    KnownProvider {
        domains: &["icloud.com", "me.com", "mac.com"],
        imap: "imap.mail.me.com",
        smtp: "smtp.mail.me.com",
        smtp_port: 587,
        smtp_security: Security::StartTls,
    },
    KnownProvider {
        domains: &["fastmail.com", "fastmail.fm"],
        imap: "imap.fastmail.com",
        smtp: "smtp.fastmail.com",
        smtp_port: 465,
        smtp_security: Security::Tls,
    },
    KnownProvider {
        domains: &["yandex.ru", "yandex.com", "ya.ru"],
        imap: "imap.yandex.com",
        smtp: "smtp.yandex.com",
        smtp_port: 465,
        smtp_security: Security::Tls,
    },
    KnownProvider {
        domains: &["mail.ru", "inbox.ru", "list.ru", "bk.ru", "internet.ru"],
        imap: "imap.mail.ru",
        smtp: "smtp.mail.ru",
        smtp_port: 465,
        smtp_security: Security::Tls,
    },
    KnownProvider {
        domains: &[
            "outlook.com",
            "outlook.de",
            "outlook.es",
            "outlook.fr",
            "outlook.it",
            "hotmail.com",
            "hotmail.co.uk",
            "hotmail.de",
            "hotmail.es",
            "hotmail.fr",
            "hotmail.it",
            "live.com",
            "live.co.uk",
            "live.fr",
            "live.nl",
            "live.ru",
            "msn.com",
        ],
        imap: "outlook.office365.com",
        smtp: "smtp-mail.outlook.com",
        smtp_port: 587,
        smtp_security: Security::StartTls,
    },
    KnownProvider {
        domains: &["yahoo.com", "ymail.com"],
        imap: "imap.mail.yahoo.com",
        smtp: "smtp.mail.yahoo.com",
        smtp_port: 465,
        smtp_security: Security::Tls,
    },
];

const IMAP_TLS_PORT: u16 = 993;
const SMTP_TLS_PORT: u16 = 465;

impl ProviderPreset {
    pub fn for_address(address: &str) -> Self {
        let domain = address
            .rsplit_once('@')
            .map_or(address, |(_, domain)| domain)
            .to_lowercase();
        let known = KNOWN_PROVIDERS
            .iter()
            .find(|provider| provider.domains.contains(&domain.as_str()));
        match known {
            Some(provider) => Self {
                imap: Endpoint::new(provider.imap, IMAP_TLS_PORT, Security::Tls, address),
                smtp: Endpoint::new(
                    provider.smtp,
                    provider.smtp_port,
                    provider.smtp_security,
                    address,
                ),
            },
            None => Self {
                imap: Endpoint::new(
                    &format!("imap.{domain}"),
                    IMAP_TLS_PORT,
                    Security::Tls,
                    address,
                ),
                smtp: Endpoint::new(
                    &format!("smtp.{domain}"),
                    SMTP_TLS_PORT,
                    Security::Tls,
                    address,
                ),
            },
        }
    }
}
