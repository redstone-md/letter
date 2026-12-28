use serde::{Deserialize, Serialize};

/// A person or a service that sends and receives mail.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Address {
    pub name: String,
    pub email: String,
}

impl Address {
    pub fn new(name: impl Into<String>, email: impl Into<String>) -> Self {
        Self {
            name: name.into().trim().to_owned(),
            email: email.into().trim().to_lowercase(),
        }
    }

    pub fn display_name(&self) -> &str {
        if self.name.is_empty() {
            &self.email
        } else {
            &self.name
        }
    }

    pub fn is(&self, email: &str) -> bool {
        self.email.eq_ignore_ascii_case(email.trim())
    }

    /// Whether a server could take it: a name, one @ and a domain.
    pub fn is_complete(&self) -> bool {
        let parts = self.email.split_once('@');
        let is_whole = |(name, domain): (&str, &str)| {
            !name.is_empty() && !domain.is_empty() && !domain.contains('@')
        };
        parts.is_some_and(is_whole) && !self.email.contains(char::is_whitespace)
    }

    /// How it stands in a recipient field, so that `parse_list` reads it again.
    pub fn typed(&self) -> String {
        if self.name.is_empty() || self.name.contains([',', ';', '<']) {
            self.email.clone()
        } else {
            format!("{} <{}>", self.name, self.email)
        }
    }

    /// Splits what a user typed into a recipient field.
    pub fn parse_list(input: &str) -> Vec<Self> {
        input
            .split([',', ';'])
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(|part| match part.rsplit_once('<') {
                Some((name, email)) => {
                    Self::new(name.trim().trim_matches('"'), email.trim_end_matches('>'))
                }
                None => Self::new("", part),
            })
            .collect()
    }
}
