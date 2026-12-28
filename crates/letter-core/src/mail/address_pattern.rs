use std::fmt;

use serde::{Deserialize, Serialize};

/// One of the owner's addresses: a single one, or `*@domain` for all of them.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum AddressPattern {
    /// Lowercase.
    Exact(String),
    /// The domain alone, lowercase.
    Domain(String),
}

impl AddressPattern {
    pub fn matches(&self, email: &str) -> bool {
        let email = email.trim();
        match self {
            Self::Exact(address) => email.to_lowercase() == *address,
            Self::Domain(domain) => email
                .rsplit_once('@')
                .is_some_and(|(_, other)| other.to_lowercase() == *domain),
        }
    }
}

impl From<String> for AddressPattern {
    fn from(text: String) -> Self {
        let text = text.trim().to_lowercase();
        match text.strip_prefix("*@") {
            Some(domain) => Self::Domain(domain.to_owned()),
            None => Self::Exact(text),
        }
    }
}

impl From<AddressPattern> for String {
    fn from(pattern: AddressPattern) -> Self {
        pattern.to_string()
    }
}

impl fmt::Display for AddressPattern {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Exact(address) => formatter.write_str(address),
            Self::Domain(domain) => write!(formatter, "*@{domain}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_domain_does_not_cover_its_subdomains_or_lookalikes() {
        let pattern = AddressPattern::from("*@Example.com".to_owned());

        assert!(pattern.matches("Sales@example.COM"));
        assert!(!pattern.matches("sales@mail.example.com"));
        assert!(!pattern.matches("sales@notexample.com"));
        assert_eq!(pattern.to_string(), "*@example.com");
    }
}
