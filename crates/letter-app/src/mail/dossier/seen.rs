//! Whether an address stood in earlier mail of the same sender.

use chrono::Datelike;
use letter_attention::{
    Facts, History, MessageKey, Party, Standing, read_records, registrable_or_self,
};
use letter_mail::MessageId;
use url::Url;

use super::{DossierReader, meetings::target};
use crate::app::triage::Fault;

/// Confirmed mail that is looked through for one answer.
const MOST_MAILS: usize = 300;

/// What confirmed mail of the sender says about a domain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seen {
    /// The year of the earliest mail that was looked at and had it.
    Since(i32),
    Never,
    /// There is no confirmed mail to compare with.
    NothingToCompare,
}

/// The registered part of the host an address leads to.
pub fn registered_domain(target: &str) -> Option<String> {
    let url = Url::parse(target).ok()?;
    let host = match url.scheme() {
        "mailto" => url.path().rsplit_once('@')?.1.to_owned(),
        _ => url.host_str()?.to_owned(),
    };
    Some(registrable_or_self(&host))
}

impl DossierReader {
    /// Looks through the latest mail of a party for links to a domain.
    pub fn seen(&self, party: &Party, domain: &str, opened: MessageId) -> Result<Seen, Fault> {
        if self.history(party)?.proven == 0 {
            return Ok(Seen::NothingToCompare);
        }
        let keys = self.work.messages_of(&target(party), None, MOST_MAILS)?;
        let mut earliest = None;
        for key in keys.unwrap_or_default() {
            if let Some(year) = self.year_of_link(&key, domain, opened)? {
                earliest = Some(earliest.map_or(year, |known: i32| known.min(year)));
            }
        }
        Ok(earliest.map_or(Seen::Never, Seen::Since))
    }

    /// The year of a confirmed mail that links to the domain.
    fn year_of_link(
        &self,
        key: &MessageKey,
        domain: &str,
        opened: MessageId,
    ) -> Result<Option<i32>, Fault> {
        let Some(id) = self.first_copy(key)?.filter(|id| *id != opened) else {
            return Ok(None);
        };
        let is_proven = |facts: Facts| facts.sender.standing == Standing::Proven;
        if !read_records(&self.store.facts(id)?)
            .facts
            .is_some_and(is_proven)
        {
            return Ok(None);
        }
        let content = self.store.content(id)?;
        let has_link = content
            .alternatives
            .iter()
            .flat_map(|part| &part.links)
            .any(|link| registered_domain(&link.target).as_deref() == Some(domain));
        Ok(if has_link {
            Some(self.store.message(id)?.sent_at.year())
        } else {
            None
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_registered_part_shows_who_owns_a_link() {
        let domain = |target: &str| registered_domain(target);

        let disguised = "https://host-nord.example.evil.test/login?next=host-nord.example";
        assert_eq!(domain(disguised).as_deref(), Some("evil.test"));
        let with_name = "https://www.host-nord.example@evil.test/";
        assert_eq!(domain(with_name).as_deref(), Some("evil.test"));
        assert_eq!(
            domain("mailto:a@mail.evil.test").as_deref(),
            Some("evil.test")
        );
        assert_eq!(domain("not an address"), None);
    }
}
