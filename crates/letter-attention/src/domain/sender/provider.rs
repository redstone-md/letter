//! Mail providers whose headers are known.

use std::net::IpAddr;

use letter_core::Hop;

use super::route::is_private;

/// How to read the headers of a mailbox, chosen by its IMAP host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Provider {
    Gmail,
    ICloud,
    /// Everything about it has to be learnt, also for Seznam, whose server id
    /// is known from a single old message.
    Other,
}

/// Where the server stands that wrote a `Received` line.
pub(super) enum Place {
    /// It took the message from outside.
    Border,
    /// Behind the border.
    Inside,
    /// Not a server of this provider, so there is no border to be found.
    Foreign,
    /// The line itself has to tell.
    Unknown,
}

impl Provider {
    pub fn of(imap_host: &str) -> Self {
        let host = imap_host.trim().trim_end_matches('.').to_lowercase();
        match host.as_str() {
            "imap.gmail.com" | "imap.googlemail.com" => Self::Gmail,
            _ if host == "imap.mail.me.com" || host.ends_with("-imap.mail.me.com") => Self::ICloud,
            _ => Self::Other,
        }
    }

    /// The names it signs its results with.
    pub fn result_servers(self) -> &'static [&'static str] {
        match self {
            Self::Gmail => &["mx.google.com"],
            // One header for each method, each under its own name.
            Self::ICloud => &[
                "arc.icloud.com",
                "bimi.icloud.com",
                "dkim-verifier.icloud.com",
                "dmarc.icloud.com",
                "spf.icloud.com",
            ],
            Self::Other => &[],
        }
    }

    /// All methods stand in one header, so a second one is forged.
    pub fn writes_one_header(self) -> bool {
        self == Self::Gmail
    }

    pub fn place_of(self, hop: &Hop) -> Place {
        let (is_border, domains): (fn(&str) -> bool, &[&str]) = match self {
            Self::Gmail => (|by| by == "mx.google.com", &["google.com"]),
            Self::ICloud => (
                is_icloud_border,
                &["icloud.com", "me.com", "mac.com", "apple.com"],
            ),
            Self::Other => return Place::Unknown,
        };
        let Some(by) = hop.by.as_deref() else {
            return Place::Inside;
        };
        let is_own_name = |name: &str| {
            !name.contains('.')
                || domains.iter().any(|domain| {
                    name.strip_suffix(domain)
                        .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
                })
        };
        // A stranger was let in here, so this is a border server with a new
        // name. The lines below are his, whatever they are called. Gmail shows
        // no public address on its inner lines at all.
        let is_new_border = hop.address.is_some_and(|address| !is_private(address))
            && (self == Self::Gmail || !hop.from.as_deref().is_none_or(is_own_name));
        if is_border(by) {
            Place::Border
        } else if !is_new_border && (is_own_name(by) || by.parse::<IpAddr>().is_ok()) {
            Place::Inside
        } else {
            Place::Foreign
        }
    }
}

/// `p00-icloudmta-smtpin-1`, with any number.
fn is_icloud_border(by: &str) -> bool {
    by.strip_prefix('p')
        .and_then(|rest| rest.split_once('-'))
        .is_some_and(|(number, rest)| {
            !number.is_empty()
                && number.bytes().all(|byte| byte.is_ascii_digit())
                && rest.starts_with("icloudmta")
        })
}
