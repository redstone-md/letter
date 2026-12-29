//! What a plan has to know about a whole selection.

use std::collections::{HashMap, HashSet};

use letter_accounts::AccountId;
use letter_core::{Address, Place};

use super::{
    MailStore,
    packing::unpack_long,
    rows::{kind_from_code, role_from_code},
};
use crate::domain::{
    error::MailError,
    message::MessageId,
    outline::{MailOutline, MailOutlines},
};

/// Messages whose lines one query reads.
const AT_ONCE: usize = 500;

impl MailStore {
    /// The outlines of these messages, in the order of `ids`. Those that are
    /// gone are left out. It reads one index and the senders.
    pub fn outlines_of(&self, ids: &[MessageId]) -> Result<MailOutlines, MailError> {
        let connection = self.searcher();
        let mut accounts = HashMap::new();
        let mut known = connection.prepare_cached("SELECT id, address FROM accounts")?;
        let mut rows = known.query([])?;
        while let Some(row) = rows.next()? {
            let address: String = row.get(1)?;
            accounts.insert(row.get::<_, i64>(0)?, AccountId::from_address(&address));
        }
        let mut find = connection.prepare_cached(
            "SELECT m.id, m.account, m.role, m.place, m.kind, m.seen, m.flagged, m.outgoing,
                 m.sender
             FROM json_each(?1) wanted
             CROSS JOIN messages m INDEXED BY messages_searched ON m.id = wanted.value
             ORDER BY wanted.key",
        )?;
        let mut name =
            connection.prepare_cached("SELECT name, email FROM senders WHERE id = ?1")?;
        let mut found = MailOutlines::default();
        let mut senders = HashMap::new();
        let mut rows = find.query([json(ids)])?;
        while let Some(row) = rows.next()? {
            let Some(account) = accounts.get(&row.get(1)?) else {
                continue;
            };
            let number: i64 = row.get(8)?;
            let sender = match senders.get(&number) {
                Some(sender) => *sender,
                None => {
                    let address = name.query_row([number], |row| {
                        let (name, email): (String, String) = (row.get(0)?, row.get(1)?);
                        Ok(Address::new(&name, &email))
                    })?;
                    found.senders.push(address);
                    senders.insert(number, found.senders.len() - 1);
                    found.senders.len() - 1
                }
            };
            found.messages.push(MailOutline {
                id: MessageId(row.get(0)?),
                account: account.clone(),
                role: role_from_code(row.get(2)?),
                place: Place::from_code(row.get(3)?),
                kind: row.get::<_, Option<i64>>(4)?.and_then(kind_from_code),
                seen: row.get(5)?,
                flagged: row.get(6)?,
                is_outgoing: row.get(7)?,
                sender,
            });
        }
        Ok(found)
    }

    /// Those of the messages of which only the headers are here, or which were
    /// not looked at yet.
    pub fn unread_among(&self, ids: &[MessageId]) -> Result<HashSet<MessageId>, MailError> {
        let connection = self.searcher();
        let mut find = connection.prepare_cached(
            "SELECT m.id FROM json_each(?1) wanted
             CROSS JOIN messages m ON m.id = wanted.value
             WHERE m.stage = 0 OR m.analysis = 0",
        )?;
        let found = find.query_map([json(ids)], |row| row.get(0).map(MessageId))?;
        Ok(found.collect::<Result<_, _>>()?)
    }

    /// The values of the stored lines of one kind, in their order. Messages
    /// without any are left out.
    pub fn facts_named(
        &self,
        ids: &[MessageId],
        kind: &str,
    ) -> Result<HashMap<MessageId, Vec<String>>, MailError> {
        let connection = self.searcher();
        let mut statement = connection.prepare_cached(
            "SELECT m.id, f.value
             FROM json_each(?1) wanted CROSS JOIN messages m ON m.id = wanted.value
             CROSS JOIN messages o ON o.account = m.account AND o.stamp = m.stamp
             CROSS JOIN facts f ON f.message = o.id AND f.kind = ?2
             ORDER BY m.id, f.position",
        )?;
        let mut known: HashMap<_, Vec<_>> = HashMap::new();
        for some in ids.chunks(AT_ONCE) {
            let mut rows = statement.query([json(some).as_str(), kind])?;
            while let Some(row) = rows.next()? {
                let values = known.entry(MessageId(row.get(0)?)).or_default();
                values.push(unpack_long(row, "value")?);
            }
        }
        Ok(known)
    }
}

fn json(ids: &[MessageId]) -> String {
    let ids: Vec<i64> = ids.iter().map(|id| id.0).collect();
    serde_json::Value::from(ids).to_string()
}
