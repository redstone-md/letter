//! The mail of the last 90 days that a preview is made from.

use std::{collections::HashMap, num::NonZero, sync::Arc, thread};

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{Example, Facts, History, MailKind, MessageKey, Party, Target, Triage};
use letter_core::BulkMarks;
use letter_mail::{FolderRole, ListFilter, MailError, MailScope, MailStore, MessageId, ReadStage};
use letter_work::WorkStore;

use crate::app::triage::{EvidenceMaker, Fault};

/// What a preview looks back on.
pub const WINDOW: TimeDelta = TimeDelta::days(90);
/// The newest mails that are read. Beyond it the preview says since when.
pub(super) const MOST: usize = 3_000;
/// Keys that are asked for at once.
const PAGE: usize = 500;
/// Mail that goes to many and is only there to be read.
pub const READING: [MailKind; 3] = [MailKind::Newsletter, MailKind::Advert, MailKind::Social];

/// Mail as the rules read it, with where to find each again.
#[derive(Default)]
pub(super) struct Read {
    pub examples: Vec<Example>,
    pub ids: HashMap<MessageKey, MessageId>,
    /// Mail whose text did not come from the server yet. The rules would say of
    /// it what is not true.
    pub unloaded: Vec<Example>,
}

/// Threads that read the mail of one preview. The user waits for it.
const HANDS: usize = 4;

/// Reads mail as the rules see it. It asks no server.
pub(super) struct Examples {
    pub store: Arc<MailStore>,
    pub work: Arc<WorkStore>,
    pub evidence: Arc<EvidenceMaker>,
}

impl Examples {
    /// The first copy of a mail that is still here.
    pub fn id_of(&self, key: &MessageKey) -> Result<Option<MessageId>, Fault> {
        Ok(self.store.ids_of(key)?.first().copied())
    }

    pub fn one(&self, triage: &Triage, id: MessageId) -> Result<Option<Example>, Fault> {
        Ok(self.staged(triage, id)?.map(|(example, _)| example))
    }

    /// One mail, and whether its text is here.
    fn staged(&self, triage: &Triage, id: MessageId) -> Result<Option<(Example, bool)>, Fault> {
        let pending = match self.store.pending(id) {
            Ok(pending) => pending,
            // Synchronisation may drop a mail that was found a moment ago.
            Err(MailError::MessageNotFound(_)) => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let evidence = self.evidence.of(&pending)?;
        let facts = triage.read(&evidence)?;
        let has_text = pending.state.stage > ReadStage::Headers;
        Ok(Some((Example { evidence, facts }, has_text)))
    }

    /// Received mail of a target since a moment, the newest first.
    pub fn of(&self, target: &Target, since: DateTime<Utc>) -> Result<Vec<MessageId>, Fault> {
        let mut found = Vec::new();
        let mut last: Option<MessageKey> = None;
        while found.len() < MOST {
            let page = self.work.messages_of(target, last.as_ref(), PAGE)?;
            let page = page.unwrap_or_default();
            let is_last = page.len() < PAGE;
            let mut is_older = false;
            for key in &page {
                let Some(id) = self.id_of(key)? else {
                    continue;
                };
                if id >= MessageId::first_of(since) {
                    found.push(id);
                } else {
                    is_older = true;
                }
            }
            last = page.last().cloned();
            if is_last || is_older {
                break;
            }
        }
        found.truncate(MOST);
        Ok(found)
    }

    /// Newsletters, offers and news of networks of all mailboxes.
    pub fn to_be_read(&self, since: DateTime<Utc>) -> Result<Vec<MessageId>, Fault> {
        let filter = ListFilter {
            kinds: READING.to_vec(),
            ..ListFilter::default()
        };
        let mut found = Vec::new();
        for role in [FolderRole::Inbox, FolderRole::Archive, FolderRole::Other] {
            let scope = MailScope::Role {
                account: None,
                role,
            };
            found.extend(self.store.list_ids(&scope, &filter, Some(MOST))?);
        }
        found.retain(|id| *id >= MessageId::first_of(since));
        found.sort_unstable_by(|one, other| other.cmp(one));
        found.truncate(MOST);
        Ok(found)
    }

    /// Reads each once, also when it has copies in several folders.
    pub fn read(
        &self,
        triage: &Triage,
        ids: &[MessageId],
        is_wanted: impl Fn(&Example) -> bool,
    ) -> Result<Read, Fault> {
        let mut read = Read::default();
        for (id, example, has_text) in self.at_once(triage, ids)? {
            let key = &example.evidence.key;
            if example.evidence.is_outgoing || read.ids.contains_key(key) || !is_wanted(&example) {
                continue;
            }
            read.ids.insert(key.clone(), id);
            if has_text {
                read.examples.push(example);
            } else {
                read.unloaded.push(example);
            }
        }
        Ok(read)
    }

    /// Several threads read, and the order stays.
    fn at_once(
        &self,
        triage: &Triage,
        ids: &[MessageId],
    ) -> Result<Vec<(MessageId, Example, bool)>, Fault> {
        let hands = thread::available_parallelism().map_or(1, NonZero::get);
        let share = ids.len().div_ceil(hands.min(HANDS)).max(1);
        let read = |ids: &[MessageId]| {
            let read = ids.iter().filter_map(|id| {
                let found = self.staged(triage, *id).transpose()?;
                Some(found.map(|(example, has_text)| (*id, example, has_text)))
            });
            read.collect::<Result<Vec<_>, Fault>>()
        };
        thread::scope(|scope| {
            let shares = ids.chunks(share);
            let hands: Vec<_> = shares.map(|ids| scope.spawn(move || read(ids))).collect();
            let mut all = Vec::with_capacity(ids.len());
            for hand in hands {
                match hand.join() {
                    Ok(read) => all.extend(read?),
                    Err(panic) => std::panic::resume_unwind(panic),
                }
            }
            Ok(all)
        })
    }
}

pub(super) fn target_of(party: &Party) -> Target {
    match party {
        Party::Organisation(id) => Target::Organisation(id.clone()),
        Party::Person(address) => Target::Sender(address.clone()),
    }
}

/// The marks that make a mail bulk mail for the gate.
pub(super) fn is_marked(example: &Example) -> bool {
    has_marks(&example.evidence.content.bulk)
}

/// What to agree about when this is an issue of a newsletter.
pub(super) fn newsletter_of(example: &Example) -> Option<Target> {
    newsletter_in(&example.evidence.content.bulk, &example.facts)
}

/// Services put the same marks on the reports of their machines, and those are
/// texts.
pub(super) fn newsletter_in(bulk: &BulkMarks, facts: &Facts) -> Option<Target> {
    let is_issue = has_marks(bulk) && READING.contains(&facts.kind);
    is_issue.then(|| match &bulk.list_id {
        Some(list) => Target::Newsletter(list.clone()),
        None => Target::Sender(facts.sender.address.clone()),
    })
}

fn has_marks(bulk: &BulkMarks) -> bool {
    bulk.list_id.is_some() || bulk.unsubscribe.is_some()
}
