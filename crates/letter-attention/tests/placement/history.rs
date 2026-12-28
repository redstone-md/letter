use std::sync::Mutex;

use chrono::{DateTime, Utc};
use letter_attention::{
    AccountId, History, Observation, Party, PortError, Recorded, SenderHistory, TextHistory,
    TextKey,
};

/// The history of all mail, in memory.
pub struct Remembered {
    seen: Mutex<Vec<Observation>>,
    pub read_back_to: Mutex<Option<DateTime<Utc>>>,
}

impl Remembered {
    pub fn new(read_back_to: DateTime<Utc>) -> Self {
        Self {
            seen: Mutex::default(),
            read_back_to: Mutex::new(Some(read_back_to)),
        }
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
        let seen = self.seen.lock().expect("history");
        let count = seen
            .iter()
            .filter(|it| it.at < before && it.party == *party)
            .count();
        Ok(SenderHistory {
            count: u32::try_from(count).expect("few mails"),
            ..SenderHistory::default()
        })
    }

    fn address(&self, _: &str, _: DateTime<Utc>) -> Result<SenderHistory, PortError> {
        Ok(SenderHistory::default())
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

    fn read_back_to(&self, _: &AccountId) -> Result<Option<DateTime<Utc>>, PortError> {
        Ok(*self.read_back_to.lock().expect("history"))
    }

    fn set_read_back_to(&self, _: &AccountId, date: DateTime<Utc>) -> Result<(), PortError> {
        *self.read_back_to.lock().expect("history") = Some(date);
        Ok(())
    }
}
