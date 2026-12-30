//! What an invitation says, in the words of its card.

use chrono::NaiveDate;
use letter_attention::{CaseId, CaseState};
use letter_core::{Attachment, Attendance, CalendarMethod, CalendarPart, CalendarTime};
use letter_mail::{MeetingState, MessageId};
use rust_i18n::t;

use super::{
    super::dossier::{CaseFile, MeetingNews, Trust},
    recurrence::Recurrence,
};
use crate::shared::{dates::DateLabel, plural::plural};

/// An invitation in the open thread.
#[derive(Debug, Clone)]
pub struct Meeting {
    pub message: MessageId,
    pub part: CalendarPart,
    /// What other mail says about it.
    pub news: Option<MeetingNews>,
    /// What the user answered in this run, and whether that is out.
    pub given: Option<(Attendance, bool)>,
    /// The user organises it.
    pub is_own: bool,
    /// The case that is nothing but this appointment, while it is open.
    pub case: Option<CaseId>,
    /// Its file among the attachments of the message.
    pub file: Option<usize>,
    /// It still waits for the user.
    pub is_open: bool,
    /// The card of a case stands above and has the actions.
    pub is_beside_case: bool,
    pub trust: Trust,
}

impl Meeting {
    pub fn file_among(attachments: &[Attachment]) -> Option<usize> {
        attachments.iter().position(|file| {
            matches!(
                file.media_type.as_str(),
                "text/calendar" | "application/ics"
            ) || file.name.to_lowercase().ends_with(".ics")
        })
    }

    /// What it says is only a claim.
    pub(super) fn is_doubtful(&self) -> bool {
        let is_disputed = self.news.as_ref().is_some_and(|it| it.disputes.is_some());
        is_disputed || matches!(self.trust, Trust::Unconfirmed | Trust::Contradicted)
    }

    pub(super) fn is_cancellation(&self) -> bool {
        self.part.method == CalendarMethod::Cancel
    }

    /// Anybody can write that a meeting is off; who believes it misses it.
    pub(super) fn is_cancelled(&self) -> bool {
        let state = self.news.as_ref().map(|news| news.state);
        let is_by_other =
            matches!(state, Some(MeetingState::Cancelled { by }) if by != self.message);
        is_by_other || self.is_cancellation() && self.trust == Trust::Confirmed
    }

    /// Whether the case is nothing but this appointment.
    pub fn says_all_of(&self, file: &CaseFile) -> bool {
        let content = &file.case.content;
        let is_its_case = content.invitation.as_ref() == Some(&self.part.uid);
        let starts = self.part.starts.as_ref().and_then(|time| time.at);
        let has_own_date = content
            .due
            .as_ref()
            .is_some_and(|due| due.at.is_some() && due.at != starts);
        let has_ended = file.case.state == CaseState::Done;
        is_its_case && (has_ended || content.consequence.is_none() && !has_own_date)
    }

    /// `Thu 7 Jan 2027, 10:00–10:45`, in the time of the reader.
    pub(super) fn when(&self) -> Option<String> {
        let starts = self.part.starts.as_ref()?;
        if starts.is_whole_day {
            return Some(self.days(starts));
        }
        let Some(at) = starts.at else {
            return Some(starts.written.clone());
        };
        let from = DateLabel::new(at);
        let until = self.part.ends.as_ref().and_then(|ends| ends.at);
        Some(match until.map(DateLabel::new) {
            Some(until) if until.date() == from.date() => {
                format!("{}–{}", from.exact(), until.time())
            }
            Some(until) => format!("{} – {}", from.exact(), until.exact()),
            None => from.exact(),
        })
    }

    /// One day or several. The end is written as the day after the last one.
    fn days(&self, starts: &CalendarTime) -> String {
        let first = day_of(starts);
        let end = self.part.ends.as_ref().and_then(day_in);
        let last = end.and_then(|end| end.pred_opt());
        match (day_in(starts), last) {
            (Some(from), Some(last)) if last > from => {
                format!("{first} – {}", DateLabel::whole_day(last))
            }
            _ => first,
        }
    }

    /// How the organiser wrote the time, when it reads differently here.
    pub(super) fn zone_note(&self) -> Option<String> {
        let starts = self.part.starts.as_ref();
        let starts = starts.filter(|starts| !starts.is_whole_day)?;
        let Some(at) = starts.at else {
            return Some(t!("meeting.zone_unknown").into_owned());
        };
        let (_, written) = starts.written.split_once(' ')?;
        let differs = DateLabel::new(at).time() != written;
        differs.then(|| t!("meeting.your_time", time = written, zone = starts.zone).into_owned())
    }

    pub(super) fn change_note(&self) -> Option<String> {
        let was = self.news.as_ref()?.was.as_ref()?;
        let was = match was.at {
            _ if was.is_whole_day => day_of(was),
            Some(at) => {
                let (was, now) = (DateLabel::new(at), self.part.starts.as_ref()?.at);
                let is_same_day = now.is_some_and(|now| DateLabel::new(now).date() == was.date());
                if is_same_day { was.time() } else { was.exact() }
            }
            None => was.written.clone(),
        };
        Some(t!("meeting.changed", was = was).into_owned())
    }

    /// How often, where, and with how many people.
    pub(super) fn details(&self) -> Option<String> {
        let part = &self.part;
        let people = part.attendees.len() as u64;
        let parts = [
            Recurrence::read(&part.recurrence).map(|often| often.words()),
            Some(part.location.clone()),
            (people > 0).then(|| plural("meeting.people", people)),
        ];
        let parts: Vec<_> = parts
            .into_iter()
            .flatten()
            .filter(|text| !text.is_empty())
            .collect();
        (!parts.is_empty()).then(|| parts.join(" · "))
    }
}

/// A whole day belongs to no time zone.
fn day_of(time: &CalendarTime) -> String {
    day_in(time).map_or_else(|| time.written.clone(), DateLabel::whole_day)
}

fn day_in(time: &CalendarTime) -> Option<NaiveDate> {
    let day = time.written.split(' ').next()?;
    NaiveDate::parse_from_str(day, "%Y-%m-%d").ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_confirmed_sender_cancels_a_meeting() {
        let day = |written: &str| CalendarTime {
            at: None,
            written: written.to_owned(),
            zone: String::new(),
            is_whole_day: true,
        };
        let meeting = |trust| Meeting {
            message: MessageId(1),
            part: CalendarPart {
                method: CalendarMethod::Cancel,
                uid: "a".to_owned(),
                sequence: 1,
                title: String::new(),
                location: String::new(),
                organiser: None,
                attendees: Vec::new(),
                starts: Some(day("2027-01-20")),
                ends: Some(day("2027-01-23")),
                recurrence: String::new(),
            },
            news: None,
            given: None,
            is_own: false,
            case: None,
            file: None,
            is_open: true,
            is_beside_case: false,
            trust,
        };

        assert!(meeting(Trust::Confirmed).is_cancelled());
        assert!(!meeting(Trust::Unconfirmed).is_cancelled());
        // The end is the day after the last one.
        let when = meeting(Trust::Unchecked).when().expect("a time");
        assert!(when.contains("20 Jan") && when.ends_with("22 Jan 2027"));
    }
}
