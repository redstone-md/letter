//! What an invitation said before it was changed.

use letter_attention::{History, Party, Target};
use letter_core::{CalendarMethod, CalendarPart, CalendarTime};
use letter_mail::{Message, MessageId};

use super::{Dossier, DossierReader, Letter};
use crate::app::triage::Fault;

/// Mail of the organiser that is looked through for the earlier version.
const MOST_MAILS: usize = 100;

impl Dossier {
    /// The newest invitation of a thread. An answer to one is none.
    pub fn invitation<'a>(
        &'a self,
        thread: &'a [Message],
    ) -> Option<(&'a Message, &'a CalendarPart)> {
        thread.iter().rev().find_map(|message| {
            let part = self.letters.get(&message.id)?.appointment()?;
            (part.method != CalendarMethod::Reply).then_some((message, part))
        })
    }
}

impl DossierReader {
    /// The time that the version before this one named, if it was another.
    pub(super) fn moved_from(
        &self,
        id: MessageId,
        part: &CalendarPart,
        letter: &Letter,
    ) -> Result<Option<CalendarTime>, Fault> {
        let Some(facts) = letter.facts.as_ref().filter(|_| part.sequence > 0) else {
            return Ok(None);
        };
        let target = target(&facts.sender.party);
        let mut versions = Vec::new();
        let keys = self.work.messages_of(&target, None, MOST_MAILS)?;
        for key in keys.unwrap_or_default() {
            if let Some(other) = self.first_copy(&key)?.filter(|other| *other != id) {
                versions.extend(self.store.content(other)?.calendar);
            }
        }
        Ok(earlier_time(part, &versions))
    }
}

/// All mail of one side.
pub(super) fn target(party: &Party) -> Target {
    match party {
        Party::Organisation(id) => Target::Organisation(id.clone()),
        Party::Person(address) => Target::Sender(address.clone()),
    }
}

fn earlier_time(part: &CalendarPart, versions: &[CalendarPart]) -> Option<CalendarTime> {
    let older = versions
        .iter()
        .filter(|other| other.uid == part.uid && other.sequence < part.sequence);
    let starts = older.max_by_key(|other| other.sequence)?.starts.clone()?;
    let now = part.starts.as_ref();
    let is_moved = now.is_none_or(|now| (now.at, &now.written) != (starts.at, &starts.written));
    is_moved.then_some(starts)
}
