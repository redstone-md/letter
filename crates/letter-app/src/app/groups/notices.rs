//! What machines report: one group for each thing and what is said about it.

use std::{cmp::Reverse, collections::HashMap};

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::AccountId;
use letter_attention::{
    Incident, Incidents as _, MessageKey, Party, ServiceState, StateEvent, Stream, read_records,
};
use letter_core::MailKind;
use letter_mail::MessageId;

use super::{ENOUGH, GroupReader, Standing, WEEK};
use crate::app::triage::Fault;

/// Fewer troubles that ended say nothing about the next one.
const FEW: usize = 3;
const DAYS: usize = 7;
/// Organisations write like this as well, and none of it is a notice.
const NO_NOTICE: [MailKind; 3] = [MailKind::Person, MailKind::Newsletter, MailKind::Advert];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamState {
    Trouble { since: DateTime<Utc> },
    Normal { since: DateTime<Utc> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoticeGroup {
    pub party: Party,
    /// Set for notices that report a state.
    pub stream: Option<Stream>,
    pub who: String,
    pub address: String,
    /// The subject of the newest mail.
    pub title: String,
    pub account: AccountId,
    pub state: Option<StreamState>,
    /// How long a trouble usually lasts.
    pub usual: Option<TimeDelta>,
    /// "Tell me if open longer than"; `None` stands for the usual limit.
    pub limit: Option<TimeDelta>,
    /// Mails of each of the last seven days, today last.
    pub days: [u32; DAYS],
    /// The newest first.
    pub mails: Vec<MessageKey>,
    pub newest: MessageId,
    /// The newest mail of each state: together they are the texts of the group.
    pub voices: Vec<MessageId>,
    pub last_at: DateTime<Utc>,
    pub standing: Standing,
}

impl NoticeGroup {
    pub fn this_week(&self) -> u32 {
        self.days.iter().sum()
    }

    pub fn is_open(&self) -> bool {
        matches!(self.state, Some(StreamState::Trouble { .. }))
    }
}

/// Mails that belong together, before anything else is known about them.
struct Heap {
    party: Party,
    /// The newest first, with the state that each reports.
    mails: Vec<(MessageKey, DateTime<Utc>, Option<ServiceState>)>,
}

impl GroupReader {
    pub(super) fn notices(
        &self,
        since: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Result<Vec<NoticeGroup>, Fault> {
        let mut groups = Vec::new();
        let mut streams: HashMap<Stream, Vec<StateEvent>> = HashMap::new();
        for event in self.work.states_since(since)? {
            let stream = event.stream.clone();
            streams.entry(stream).or_default().push(event);
        }
        for (stream, events) in streams {
            let mails = events.iter();
            let mails = mails.map(|it| (it.message.clone(), it.at, Some(it.state)));
            let heap = Heap {
                party: stream.party.clone(),
                mails: mails.collect(),
            };
            let Some(mut group) = self.group(heap, now)? else {
                continue;
            };
            group.limit = self.work.limit(&stream)?;
            let incidents = Incident::all_in(events.clone());
            group.usual = usual_length(&incidents);
            group.state = state_of(&incidents, &events);
            group.stream = Some(stream);
            groups.push(group);
        }
        let mut texts: HashMap<(Party, String), Heap> = HashMap::new();
        for notice in self.work.repeated_since(since)? {
            let key = (notice.party.clone(), notice.subject_mask);
            let heap = texts.entry(key).or_insert_with(|| Heap {
                party: notice.party,
                mails: Vec::new(),
            });
            heap.mails.push((notice.message, notice.at, None));
        }
        for heap in texts.into_values() {
            groups.extend(self.group(heap, now)?);
        }
        groups.sort_by_key(|group| {
            let open_since = match group.state {
                Some(StreamState::Trouble { since }) => Some(since),
                _ => None,
            };
            let count = (group.this_week(), group.mails.len());
            (
                open_since.is_none(),
                open_since,
                Reverse(count),
                group.newest,
            )
        });
        Ok(groups)
    }

    fn group(&self, heap: Heap, now: DateTime<Utc>) -> Result<Option<NoticeGroup>, Fault> {
        let Heap { party, mails } = heap;
        if mails.len() < ENOUGH {
            return Ok(None);
        }
        // The newest of each state speaks for its text.
        let mut speakers: Vec<(Option<ServiceState>, MessageId)> = Vec::new();
        for (key, _, state) in &mails {
            if speakers.iter().any(|(known, _)| known == state) {
                continue;
            }
            if let Some(id) = self.store.ids_of(key)?.first() {
                speakers.push((*state, *id));
            }
            if speakers.len() == 2 || state.is_none() {
                break;
            }
        }
        let ids: Vec<_> = speakers.iter().map(|(_, id)| *id).collect();
        let Some(newest) = ids.iter().max().copied() else {
            return Ok(None);
        };
        let Some(row) = self.row(newest)? else {
            return Ok(None);
        };
        let facts = read_records(&self.store.facts(newest)?).facts;
        if facts.is_none_or(|facts| NO_NOTICE.contains(&facts.kind)) {
            return Ok(None);
        }
        let mut days = [0; DAYS];
        for (_, at, _) in &mails {
            let ago = now - *at;
            if ago < WEEK
                && let Some(day) = usize::try_from(ago.num_days())
                    .ok()
                    .and_then(|ago| (DAYS - 1).checked_sub(ago))
            {
                days[day] += 1;
            }
        }
        Ok(Some(NoticeGroup {
            party,
            stream: None,
            who: row.from.display_name().to_owned(),
            address: row.from.email.clone(),
            title: row.subject,
            account: row.account,
            state: None,
            usual: None,
            limit: None,
            days,
            last_at: mails.first().map_or(now, |(_, at, _)| *at),
            mails: mails.into_iter().map(|(key, ..)| key).collect(),
            newest,
            standing: self.standing(&ids)?,
            voices: ids,
        }))
    }
}

fn usual_length(incidents: &[Incident]) -> Option<TimeDelta> {
    let lengths = incidents.iter();
    let lengths = lengths.filter_map(|it| Some(it.ended_at? - it.started_at));
    let mut lengths: Vec<_> = lengths.collect();
    lengths.sort_unstable();
    (lengths.len() >= FEW).then(|| lengths[lengths.len() / 2])
}

/// Normal since the last good notice that ended something, or since the first
/// one when nothing ever broke.
fn state_of(incidents: &[Incident], events: &[StateEvent]) -> Option<StreamState> {
    if let Some(last) = incidents.last() {
        return Some(match last.ended_at {
            Some(since) => StreamState::Normal { since },
            None => StreamState::Trouble {
                since: last.started_at,
            },
        });
    }
    let first = events.iter().map(|event| event.at).min()?;
    Some(StreamState::Normal { since: first })
}
