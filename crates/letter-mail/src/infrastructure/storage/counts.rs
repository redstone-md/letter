use letter_accounts::AccountId;
use letter_core::Place;

use super::MailStore;
use crate::domain::{error::MailError, placement::PlaceCount};

impl MailStore {
    /// Received messages by place, in the order of `Place::ALL`. Empty places
    /// are listed with zero, so the sum can be compared.
    pub fn place_counts(&self, account: Option<&AccountId>) -> Result<Vec<PlaceCount>, MailError> {
        let mut counts = Place::ALL.map(|place| PlaceCount {
            place,
            ..PlaceCount::default()
        });
        let connection = self.reader();
        let mut statement = connection.prepare_cached(
            "SELECT c.place, SUM(c.total), SUM(c.unread)
             FROM place_counts c JOIN accounts a ON a.id = c.account
             WHERE ?1 IS NULL OR a.address = ?1 GROUP BY c.place",
        )?;
        let mut rows = statement.query([account.map(AccountId::as_str)])?;
        while let Some(row) = rows.next()? {
            let place = Place::from_code(row.get(0)?);
            if let Some(count) = counts.iter_mut().find(|count| count.place == place) {
                count.total += row.get::<_, i64>(1)?.cast_unsigned();
                count.unread += row.get::<_, i64>(2)?.cast_unsigned();
            }
        }
        Ok(counts.to_vec())
    }
}
