//! What each message teaches: the writing half of `History`.

use letter_attention::{Observation, Party, Recorded, SenderHistory, TextPrint};
use rusqlite::{Connection, OptionalExtension, params};

use super::{
    affected::{self, Comparison, Watch},
    columns::{Json, PartyName, Time},
    figures,
    names::Names,
    organisations::Organisations,
};
use crate::error::WorkError;

/// Domains above a written address that are remembered.
const PARENTS: usize = 5;

pub(super) struct Observations<'a>(pub &'a Connection);

/// What stands for the message already.
struct Known {
    texts: i64,
    has_complete: bool,
}

impl Observations<'_> {
    /// A message that was recorded before is only ever completed: reading its
    /// headers again after a rebuild does not take its text back.
    pub fn record(&self, seen: &Observation) -> Result<Recorded, WorkError> {
        let known = self.known(seen)?;
        let is_outgoing = !seen.written_to.is_empty();
        let mut watches = Vec::new();
        let mut texts = Vec::new();
        let mut recipients = Vec::new();
        if is_outgoing {
            for (recipient, watch) in self.recipients(seen)? {
                recipients.push(recipient);
                watches.extend(watch);
            }
        } else {
            watches.extend(self.sender_watches(seen)?);
            if self.adds_texts(known.as_ref(), &seen.prints) {
                texts = self.save_texts(&seen.prints)?;
                watches.extend(texts.iter().map(|(id, _)| Watch::FirstOfText(*id)));
            }
        }
        let comparison = Comparison::begin(self.0, watches)?;
        let id = self.save(seen, is_outgoing)?;
        if known.is_some() {
            self.move_in_time(id, seen)?;
        }
        // Most mail is judged twice and says the same again.
        texts.sort_unstable();
        texts.dedup_by_key(|(text, _)| *text);
        if known.as_ref().is_some_and(|known| known.texts > 0) && self.observed(id)? == texts {
            texts.clear();
        }
        if !texts.is_empty() {
            self.0
                .prepare_cached("DELETE FROM observed_texts WHERE observation = ?1")?
                .execute([id])?;
        }
        for (text, is_complete) in texts {
            self.0
                .prepare_cached(
                    "INSERT INTO observed_texts(text, at, observation, is_complete)
                     VALUES(?1, ?2, ?3, ?4) ON CONFLICT DO NOTHING",
                )?
                .execute(params![text, Time(seen.at), id, is_complete])?;
        }
        for recipient in recipients {
            self.0
                .prepare_cached(
                    "INSERT INTO written(recipient, at, observation) VALUES(?1, ?2, ?3)
                     ON CONFLICT DO NOTHING",
                )?
                .execute(params![recipient, Time(seen.at), id])?;
        }
        if let (true, false, Party::Organisation(_)) =
            (seen.is_infrastructure, is_outgoing, &seen.party)
        {
            let owner = Names(self.0).owner(&seen.party)?;
            let party = Names(self.0).find_or_add(&owner)?;
            if Watch::MarksProvider(party).moment(self.0)?.is_some() {
                Organisations(self.0).sends_infrastructure(owner.trim_start_matches("o:"))?;
            }
        }
        Ok(Recorded {
            is_new: known.is_none(),
            affected: comparison.finish(self.0, &seen.key, seen.at.timestamp_millis())?,
        })
    }

    fn known(&self, seen: &Observation) -> Result<Option<Known>, WorkError> {
        Ok(self
            .0
            .prepare_cached(
                "SELECT COUNT(t.text), COALESCE(MAX(t.is_complete), 0)
                 FROM observations o LEFT JOIN observed_texts t ON t.observation = o.id
                 WHERE o.message = ?1 GROUP BY o.id",
            )?
            .query_row([seen.key.to_string()], |row| {
                Ok(Known {
                    texts: row.get(0)?,
                    has_complete: row.get(1)?,
                })
            })
            .optional()?)
    }

    /// The texts of a recorded message with their completeness, in order.
    fn observed(&self, id: i64) -> Result<Vec<(i64, bool)>, WorkError> {
        let mut statement = self.0.prepare_cached(
            "SELECT text, is_complete FROM observed_texts WHERE observation = ?1 ORDER BY text",
        )?;
        let texts = statement.query_map([id], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(texts.collect::<Result<_, _>>()?)
    }

    fn adds_texts(&self, known: Option<&Known>, prints: &[TextPrint]) -> bool {
        let is_complete = prints.iter().any(|print| print.is_complete);
        !prints.is_empty()
            && known.is_none_or(|known| known.texts == 0 || is_complete || !known.has_complete)
    }

    fn save(&self, seen: &Observation, is_outgoing: bool) -> Result<i64, WorkError> {
        let names = Names(self.0);
        let sender = if is_outgoing {
            None
        } else {
            Some((
                names.find_or_add(&PartyName::text(&seen.party))?,
                names.find_or_add(&names.owner(&seen.party)?)?,
                names.find_or_add(&PartyName::address(&seen.address))?,
            ))
        };
        let saved = self
            .0
            .prepare_cached(
                "INSERT INTO observations(message, at, origin, party, address, is_proven, hop,
                     is_infrastructure, names_mine, figures)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT(message) DO UPDATE SET at = excluded.at, origin = excluded.origin,
                     party = excluded.party, address = excluded.address,
                     is_proven = MAX(is_proven, excluded.is_proven),
                     hop = COALESCE(excluded.hop, hop),
                     is_infrastructure = MAX(is_infrastructure, excluded.is_infrastructure),
                     names_mine = MAX(names_mine, excluded.names_mine),
                     figures = COALESCE(excluded.figures, figures)
                 WHERE (at, origin, party, address, is_proven, hop, is_infrastructure, names_mine,
                         figures)
                     IS NOT (excluded.at, excluded.origin, excluded.party, excluded.address,
                         MAX(is_proven, excluded.is_proven), COALESCE(excluded.hop, hop),
                         MAX(is_infrastructure, excluded.is_infrastructure),
                         MAX(names_mine, excluded.names_mine),
                         COALESCE(excluded.figures, figures))
                 RETURNING id",
            )?
            .query_row(
                params![
                    seen.key.to_string(),
                    Time(seen.at),
                    sender.map(|sender| sender.0),
                    sender.map(|sender| sender.1),
                    sender.map(|sender| sender.2),
                    seen.is_proven,
                    seen.hop
                        .map(SenderHistory::network)
                        .map(|hop| hop.to_string()),
                    seen.is_infrastructure,
                    seen.names_mine,
                    figures::write(&seen.figures),
                ],
                |row| row.get(0),
            )
            .optional()?;
        match saved {
            Some(id) => Ok(id),
            // It stands there already, word for word.
            None => Ok(self
                .0
                .prepare_cached("SELECT id FROM observations WHERE message = ?1")?
                .query_row([seen.key.to_string()], |row| row.get(0))?),
        }
    }

    /// The date of a message may become exact with a further reading.
    fn move_in_time(&self, id: i64, seen: &Observation) -> Result<(), WorkError> {
        for table in ["observed_texts", "written"] {
            self.0
                .prepare_cached(&format!(
                    "UPDATE {table} SET at = ?2 WHERE observation = ?1 AND at <> ?2"
                ))?
                .execute(params![id, Time(seen.at)])?;
        }
        Ok(())
    }

    fn sender_watches(&self, seen: &Observation) -> Result<Vec<Watch>, WorkError> {
        let names = Names(self.0);
        let party = names.find_or_add(&names.owner(&seen.party)?)?;
        let address = names.find_or_add(&PartyName::address(&seen.address))?;
        let hop = seen
            .hop
            .map(SenderHistory::network)
            .map(|hop| hop.to_string());
        Ok(affected::of_sender(
            &seen.party,
            party,
            address,
            hop.as_deref(),
            seen.is_infrastructure,
        ))
    }

    /// The text ids with their completeness. The sentences stand apart from
    /// the rest of a print, because as JSON they are three times as large. A
    /// print of an earlier program lacks the name of the sender and what was
    /// added since, so the same text of today takes its place.
    fn save_texts(&self, prints: &[TextPrint]) -> Result<Vec<(i64, bool)>, WorkError> {
        let names = Names(self.0);
        let mut texts = Vec::new();
        for print in prints {
            let sentences: Vec<u8> = print
                .sentences
                .iter()
                .flat_map(|sentence| sentence.to_le_bytes())
                .collect();
            let rest = TextPrint {
                sentences: Vec::new(),
                ..print.clone()
            };
            self.0
                .prepare_cached(
                    "INSERT INTO texts(key, origin, party, print, sentences)
                     VALUES(?1, ?2, ?3, ?4, ?5)
                     ON CONFLICT(key) DO UPDATE SET
                         print = excluded.print, sentences = excluded.sentences
                     WHERE COALESCE(json_extract(excluded.print, '$.is_complete'), 0)
                         + (json_extract(print, '$.sender_name') IS NULL)
                         > COALESCE(json_extract(print, '$.is_complete'), 0)",
                )?
                .execute(params![
                    print.key.0,
                    names.find_or_add(&PartyName::text(&print.party))?,
                    names.find_or_add(&names.owner(&print.party)?)?,
                    Json(rest),
                    sentences,
                ])?;
            let id = self
                .0
                .prepare_cached("SELECT id FROM texts WHERE key = ?1")?
                .query_row([&print.key.0], |row| row.get(0))?;
            texts.push((id, print.is_complete));
        }
        Ok(texts)
    }

    /// Every address the user wrote to and the domains above it, so that "I
    /// wrote to someone there" is one lookup.
    fn recipients(&self, seen: &Observation) -> Result<Vec<(i64, Option<Watch>)>, WorkError> {
        let names = Names(self.0);
        let mut recipients = Vec::new();
        for address in &seen.written_to {
            let address = address.trim().to_lowercase();
            let id = names.find_or_add(&PartyName::address(&address))?;
            recipients.push((id, Some(Watch::FirstWrittenToAddress(id))));
            let Some((_, domain)) = address.rsplit_once('@') else {
                continue;
            };
            for domain in domains_above(domain) {
                let party = Party::Organisation(letter_attention::OrganisationId::new(domain));
                let id = names.find_or_add(&PartyName::text(&party))?;
                let watch = names
                    .find(&names.owner(&party)?)?
                    .map(|party_id| {
                        Ok::<_, WorkError>(Watch::FirstWrittenToParty {
                            party: party_id,
                            names: names.all_of(&party)?,
                        })
                    })
                    .transpose()?;
                recipients.push((id, watch));
            }
        }
        recipients.sort_by_key(|(id, _)| *id);
        recipients.dedup_by_key(|(id, _)| *id);
        Ok(recipients)
    }
}

/// `a.b.example` gives `a.b.example` and `b.example`, but never `example`.
fn domains_above(domain: &str) -> impl Iterator<Item = &str> {
    domain
        .rmatch_indices('.')
        .skip(1)
        .map(|(dot, _)| &domain[dot + 1..])
        .chain(domain.contains('.').then_some(domain))
        .take(PARENTS)
}
