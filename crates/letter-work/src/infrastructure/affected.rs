//! Which later messages have to be judged again when an older one is read
//! after them.
//!
//! What the rules ask the history changes at a few moments only: the first
//! mail, the first proven one, the moment a relation exists. A message that
//! arrived after such a moment gets another answer than one before it. So only
//! the messages between the old and the new moment are affected, and while a
//! whole mailbox is read backwards each message is named a few times, not once
//! for every older one.

use letter_attention::{MessageKey, Observation, Party, SenderHistory};
use rusqlite::{Connection, OptionalExtension, ToSql, params};

use super::columns::{Columns, Json};
use crate::error::WorkError;

/// Something the rules ask about, by the numbers of `names` and `texts`.
#[derive(Debug, Clone)]
pub(super) enum Watch {
    FirstOfParty(i64),
    FirstOfAddress(i64),
    FirstProven(i64),
    ProvenRelation(i64),
    RouteRelation {
        party: i64,
        hop: String,
    },
    /// The mail that makes the organisation a provider.
    MarksProvider(i64),
    FirstOfText(i64),
    FirstWrittenToAddress(i64),
    FirstWrittenToParty {
        party: i64,
        names: Json<Vec<String>>,
    },
}

impl Watch {
    /// Mail after this moment gets the changed answer.
    pub fn moment(&self, work: &Connection) -> Result<Option<i64>, WorkError> {
        match self {
            Self::FirstOfParty(id) => first(
                work,
                "observations",
                "party = ?1 AND is_proven IN (0, 1)",
                [id],
            ),
            Self::FirstOfAddress(id) => first(
                work,
                "observations",
                "address = ?1 AND is_proven IN (0, 1)",
                [id],
            ),
            Self::FirstProven(id) => {
                first(work, "observations", "party = ?1 AND is_proven = 1", [id])
            }
            Self::MarksProvider(id) => provider(work, *id),
            Self::FirstOfText(id) => first(work, "observed_texts", "text = ?1", [id]),
            Self::FirstWrittenToAddress(id) => first(work, "written", "recipient = ?1", [id]),
            Self::FirstWrittenToParty { names, .. } => first(
                work,
                "written",
                "recipient IN (SELECT id FROM names
                     WHERE name IN (SELECT value FROM json_each(?1)))",
                [names],
            ),
            Self::ProvenRelation(id) => relation(work, "party = ?1 AND is_proven = ?2", (id, &1)),
            Self::RouteRelation { party, hop } => {
                relation(work, "party = ?1 AND hop = ?2", (party, hop))
            }
        }
    }

    /// Messages the question concerns that arrived after `from`, up to and
    /// including `until`.
    fn messages(
        &self,
        work: &Connection,
        from: i64,
        until: i64,
    ) -> Result<Vec<MessageKey>, WorkError> {
        let (condition, id) = match self {
            Self::FirstOfAddress(id) | Self::FirstWrittenToAddress(id) => {
                ("address = ?1 AND is_proven IN (0, 1) AND", id)
            }
            Self::FirstOfText(id) => (
                "id IN (SELECT observation FROM observed_texts
                     WHERE text = ?1 AND at > ?2 AND at <= ?3) AND",
                id,
            ),
            Self::FirstOfParty(party)
            | Self::FirstProven(party)
            | Self::ProvenRelation(party)
            | Self::MarksProvider(party)
            | Self::RouteRelation { party, .. }
            | Self::FirstWrittenToParty { party, .. } => {
                ("party = ?1 AND is_proven IN (0, 1) AND", party)
            }
        };
        let mut statement = work.prepare_cached(&format!(
            "SELECT message FROM observations WHERE {condition} at > ?2 AND at <= ?3"
        ))?;
        let keys = statement.query_map(params![id, from, until], |row| row.key("message"))?;
        Ok(keys.collect::<Result<_, _>>()?)
    }
}

/// Takes the moments before a write and compares them afterwards.
pub(super) struct Comparison {
    before: Vec<(Watch, Option<i64>)>,
}

impl Comparison {
    pub fn begin(work: &Connection, watches: Vec<Watch>) -> Result<Self, WorkError> {
        let before = watches
            .into_iter()
            .map(|watch| {
                let moment = watch.moment(work)?;
                Ok((watch, moment))
            })
            .collect::<Result<_, WorkError>>()?;
        Ok(Self { before })
    }

    /// Messages later than `at` whose answers differ now, without the message
    /// that was written.
    pub fn finish(
        self,
        work: &Connection,
        written: &MessageKey,
        at: i64,
    ) -> Result<Vec<MessageKey>, WorkError> {
        let mut affected = Vec::new();
        for (watch, before) in self.before {
            // A question without an answer is answered "never".
            let before = before.unwrap_or(i64::MAX);
            let after = watch.moment(work)?.unwrap_or(i64::MAX);
            if before != after {
                let from = before.min(after).max(at);
                affected.extend(watch.messages(work, from, before.max(after))?);
            }
        }
        affected.sort_unstable();
        affected.dedup();
        affected.retain(|key| key != written);
        Ok(affected)
    }
}

/// Watches of a party, shared by every incoming mail.
pub(super) fn of_sender(
    party: &Party,
    party_id: i64,
    address: i64,
    hop: Option<&str>,
    is_infrastructure: bool,
) -> Vec<Watch> {
    let mut watches = vec![
        Watch::FirstOfParty(party_id),
        Watch::FirstOfAddress(address),
        Watch::FirstProven(party_id),
        Watch::ProvenRelation(party_id),
    ];
    if let Some(hop) = hop {
        watches.push(Watch::RouteRelation {
            party: party_id,
            hop: hop.to_owned(),
        });
    }
    if is_infrastructure && matches!(party, Party::Organisation(_)) {
        watches.push(Watch::MarksProvider(party_id));
    }
    watches
}

fn first(
    work: &Connection,
    table: &str,
    condition: &str,
    values: impl rusqlite::Params,
) -> Result<Option<i64>, WorkError> {
    Ok(work
        .prepare_cached(&format!("SELECT MIN(at) FROM {table} WHERE {condition}"))?
        .query_row(values, |row| row.get(0))?)
}

fn relation(
    work: &Connection,
    condition: &str,
    (one, other): (&i64, &dyn ToSql),
) -> Result<Option<i64>, WorkError> {
    let enough: Option<i64> = work
        .prepare_cached(&format!(
            "SELECT at FROM observations WHERE {condition} ORDER BY at LIMIT 1 OFFSET ?3"
        ))?
        .query_row(
            params![one, other, SenderHistory::ENOUGH_MAILS - 1],
            |row| row.get(0),
        )
        .optional()?;
    let long: Option<i64> = work
        .prepare_cached(&format!(
            "SELECT MIN(at) FROM observations WHERE {condition} AND at >= ?3 +
                 (SELECT MIN(at) FROM observations WHERE {condition})"
        ))?
        .query_row(
            params![one, other, SenderHistory::ENOUGH_TIME.num_milliseconds()],
            |row| row.get(0),
        )?;
    Ok(enough.zip(long).map(|(enough, long)| enough.max(long)))
}

/// The first mail that names an own object, or the third of any.
fn provider(work: &Connection, party: i64) -> Result<Option<i64>, WorkError> {
    let query = |condition: &str, before: u32| {
        work.prepare_cached(&format!(
            "SELECT at FROM observations WHERE party = ?1 AND is_infrastructure = 1 {condition}
             ORDER BY at LIMIT 1 OFFSET ?2"
        ))?
        .query_row(params![party, before], |row| row.get::<_, i64>(0))
        .optional()
    };
    let names = query("AND names_mine = 1", 0)?;
    let several = query("", Observation::MARKING - 1)?;
    Ok(names.into_iter().chain(several).min())
}
