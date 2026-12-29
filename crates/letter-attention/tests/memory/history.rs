use std::sync::Mutex;

use chrono::{DateTime, Utc};
use letter_attention::{
    AccountId, Figure, History, MessageKey, Observation, Party, PortError, Recorded, SenderHistory,
    Target, TextHistory, TextKey,
};

/// Earlier mail in memory, with the promises of the port.
pub struct Remembered {
    seen: Mutex<Vec<Observation>>,
    pub read_back_to: Mutex<Option<DateTime<Utc>>>,
}

impl Remembered {
    pub fn new(read_back_to: Option<DateTime<Utc>>) -> Self {
        Self {
            seen: Mutex::default(),
            read_back_to: Mutex::new(read_back_to),
        }
    }

    /// Infrastructure mail of a party so far.
    #[allow(dead_code, reason = "not every test program asks")]
    pub fn infrastructure(&self, party: &Party) -> u32 {
        let seen = self.seen.lock().expect("history");
        let count = seen
            .iter()
            .filter(|mail| mail.is_infrastructure && mail.party == *party)
            .count();
        u32::try_from(count).expect("few")
    }

    fn sum(&self, before: DateTime<Utc>, concerns: impl Fn(&Observation) -> bool) -> SenderHistory {
        let mut seen = self.seen.lock().expect("history").clone();
        seen.sort_by_key(|mail| mail.at);
        let mut sum = SenderHistory::default();
        for mail in seen
            .iter()
            .filter(|mail| mail.at < before && concerns(mail))
        {
            if !mail.written_to.is_empty() {
                sum.written_to += 1;
                continue;
            }
            sum.count += 1;
            sum.first_seen.get_or_insert(mail.at);
            sum.last_seen = Some(mail.at);
            if mail.is_proven {
                sum.proven += 1;
                sum.first_proven.get_or_insert(mail.at);
                sum.last_proven = Some(mail.at);
            }
            if let Some(hop) = mail.hop {
                match sum.networks.iter_mut().find(|(known, ..)| *known == hop) {
                    Some((_, count, _, last)) => (*count, *last) = (*count + 1, mail.at),
                    None => sum.networks.push((hop, 1, mail.at, mail.at)),
                }
            }
        }
        sum
    }

    fn texts(
        &self,
        before: DateTime<Utc>,
        wanted: impl Fn(&Observation) -> bool,
    ) -> Vec<TextHistory> {
        let seen = self.seen.lock().expect("history");
        let mut texts: Vec<TextHistory> = Vec::new();
        for observation in seen.iter().filter(|it| it.at < before && wanted(it)) {
            for print in &observation.prints {
                match texts.iter_mut().find(|text| text.print.key == print.key) {
                    Some(text) => text.count += 1,
                    None => texts.push(TextHistory {
                        print: print.clone(),
                        count: 1,
                        first_seen: observation.at,
                        last_seen: observation.at,
                    }),
                }
            }
        }
        texts
    }
}

impl History for Remembered {
    fn record(&self, observation: &Observation) -> Result<Recorded, PortError> {
        let mut seen = self.seen.lock().expect("history");
        let is_new = !seen.iter().any(|known| known.key == observation.key);
        if is_new {
            seen.push(observation.clone());
        }
        Ok(Recorded {
            is_new,
            affected: Vec::new(),
        })
    }

    fn party(&self, party: &Party, before: DateTime<Utc>) -> Result<SenderHistory, PortError> {
        Ok(self.sum(before, |mail| {
            // Whom the user wrote to stands in the addresses.
            mail.party == *party
                || mail.written_to.iter().any(|to| match party {
                    Party::Organisation(id) => to.ends_with(&format!("@{}", id.as_str())),
                    Party::Person(address) => to == address,
                })
        }))
    }

    fn address(&self, address: &str, before: DateTime<Utc>) -> Result<SenderHistory, PortError> {
        Ok(self.sum(before, |mail| {
            mail.written_to.iter().any(|to| to == address)
                || mail.written_to.is_empty() && mail.address == address
        }))
    }

    fn text(&self, key: &TextKey, before: DateTime<Utc>) -> Result<Option<TextHistory>, PortError> {
        let texts = self.texts(before, |_| true);
        Ok(texts.into_iter().find(|text| text.print.key == *key))
    }

    fn texts_of(
        &self,
        party: &Party,
        before: DateTime<Utc>,
        limit: usize,
    ) -> Result<Vec<TextHistory>, PortError> {
        let mut texts = self.texts(before, |it| it.party == *party);
        texts.truncate(limit);
        Ok(texts)
    }

    fn figures_of(
        &self,
        party: &Party,
        before: DateTime<Utc>,
        limit: usize,
    ) -> Result<Vec<Vec<Figure>>, PortError> {
        let seen = self.seen.lock().expect("history");
        let mails = seen.iter().rev();
        let mails = mails.filter(|it| it.at < before && it.party == *party);
        let figures = mails.map(|mail| mail.figures.clone());
        Ok(figures.filter(|it| !it.is_empty()).take(limit).collect())
    }

    fn messages_of(
        &self,
        target: &Target,
        _: Option<&MessageKey>,
        limit: usize,
    ) -> Result<Option<Vec<MessageKey>>, PortError> {
        let Target::Text(texts) = target else {
            return Ok(None);
        };
        let seen = self.seen.lock().expect("history");
        let has_text = |mail: &&Observation| mail.prints.iter().any(|it| texts.contains(&it.key));
        let found = seen.iter().rev().filter(has_text).take(limit);
        Ok(Some(found.map(|mail| mail.key.clone()).collect()))
    }

    fn read_back_to(&self, _: &AccountId) -> Result<Option<DateTime<Utc>>, PortError> {
        Ok(*self.read_back_to.lock().expect("history"))
    }

    fn set_read_back_to(&self, _: &AccountId, date: DateTime<Utc>) -> Result<(), PortError> {
        *self.read_back_to.lock().expect("history") = Some(date);
        Ok(())
    }
}
