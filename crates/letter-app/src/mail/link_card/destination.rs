use url::Url;

use super::super::dossier::registered_domain;

/// What the user is about to open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destination {
    Link {
        target: String,
        /// The words the link stands on, when they name another address.
        claims: Option<String>,
    },
    /// Position and name of an attached file.
    File(usize, String),
}

impl Destination {
    pub fn link(target: &str, label: Option<&str>) -> Self {
        let claimed = label.map(str::trim).and_then(|label| {
            let address = if label.contains("://") {
                label.to_owned()
            } else {
                format!("https://{label}")
            };
            let is_name = label.contains('.') && !label.contains(char::is_whitespace);
            let domain = registered_domain(&address).filter(|_| is_name)?;
            (Some(domain) != registered_domain(target)).then(|| label.to_owned())
        });
        Self::Link {
            target: target.to_owned(),
            claims: claimed,
        }
    }

    pub(super) fn domain(&self) -> Option<String> {
        match self {
            Self::Link { target, .. } => registered_domain(target),
            Self::File(..) => None,
        }
    }
}

/// The host as the browser will ask for it, with foreign letters spelt out.
pub fn domain_label(target: &str) -> String {
    let url = Url::parse(target).ok();
    let host = url.as_ref().and_then(Url::host_str).map(str::to_owned);
    host.or_else(|| registered_domain(target))
        .unwrap_or_else(|| target.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_that_name_another_address_are_quoted() {
        let claims = |label| match Destination::link("https://evil.test/a", Some(label)) {
            Destination::Link { claims, .. } => claims,
            Destination::File(..) => None,
        };

        assert_eq!(
            claims("www.host.example").as_deref(),
            Some("www.host.example")
        );
        assert_eq!(claims("https://login.evil.test"), None);
        assert_eq!(claims("Open the panel."), None);
    }
}
