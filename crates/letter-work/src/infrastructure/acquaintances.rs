//! Whom of many senders the user knows.

use std::collections::HashSet;

use letter_core::PortError;

use super::columns::{Json, PartyName};
use crate::store::WorkStore;

impl WorkStore {
    /// Those of these addresses that the user has written to, in lower case.
    pub fn written_among(&self, addresses: &[&str]) -> Result<HashSet<String>, PortError> {
        let addresses: Vec<_> = addresses
            .iter()
            .map(|address| address.trim().to_lowercase())
            .collect();
        let names: Vec<_> = addresses
            .iter()
            .map(|address| PartyName::address(address))
            .collect();
        let known: HashSet<String> = self.read(|work| {
            let mut find = work.prepare_cached(
                "SELECT n.name FROM json_each(?1) wanted CROSS JOIN names n ON n.name = wanted.value
                 WHERE EXISTS (SELECT 1 FROM written w WHERE w.recipient = n.id)",
            )?;
            let found = find.query_map([Json(&names)], |row| row.get(0))?;
            Ok(found.collect::<Result<_, _>>()?)
        })?;
        let pairs = addresses.into_iter().zip(names);
        Ok(pairs
            .filter_map(|(address, name)| known.contains(&name).then_some(address))
            .collect())
    }
}
