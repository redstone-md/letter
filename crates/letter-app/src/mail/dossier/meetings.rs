//! What all the mail about a meeting says of the one that is open.

use letter_attention::{Party, Target};
use letter_core::{Address, Attendance, CalendarMethod, CalendarPart, CalendarTime};
use letter_mail::{MeetingState, Message, MessageId};

use super::{Dossier, DossierReader};
use crate::app::triage::Fault;

/// `letter_mail::Meeting` with the time that the version before it named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeetingNews {
    pub state: MeetingState,
    pub was: Option<CalendarTime>,
    pub own_answer: Option<Attendance>,
    pub guests: Vec<(Address, Attendance)>,
    /// Other mail about single dates of the series.
    pub single_dates: Vec<MessageId>,
    /// Mail that says more than its sender may be believed.
    pub claims: Vec<MessageId>,
    /// The invitation that this mail would change, if it were believed.
    pub disputes: Option<MessageId>,
}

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
    pub(super) fn meeting_news(
        &self,
        id: MessageId,
        part: &CalendarPart,
    ) -> Result<Option<MeetingNews>, Fault> {
        let Some(meeting) = self.store.meeting(id)? else {
            return Ok(None);
        };
        let was = match meeting.state {
            MeetingState::Changed { from } => {
                let versions = self.store.content(from)?.calendar;
                let before = versions.into_iter().find(|other| other.uid == part.uid);
                before.and_then(|before| before.starts)
            }
            _ => None,
        };
        Ok(Some(MeetingNews {
            state: meeting.state,
            was: was.filter(|was| is_moved(was, part)),
            own_answer: meeting.own_answer,
            guests: meeting.guests,
            single_dates: meeting.single_dates,
            claims: meeting.claims,
            disputes: meeting.disputes,
        }))
    }
}

fn is_moved(was: &CalendarTime, part: &CalendarPart) -> bool {
    let now = part.starts.as_ref();
    now.is_none_or(|now| (now.at, &now.written) != (was.at, &was.written))
}

/// All mail of one side.
pub(super) fn target(party: &Party) -> Target {
    match party {
        Party::Organisation(id) => Target::Organisation(id.clone()),
        Party::Person(address) => Target::Sender(address.clone()),
    }
}
