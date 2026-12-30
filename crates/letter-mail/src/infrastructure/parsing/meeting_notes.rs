//! The versions of meetings, and the answers to them.

use calcard::icalendar::{
    ICalendar, ICalendarComponent, ICalendarComponentType, ICalendarParameterName,
    ICalendarParameterValue, ICalendarParticipationStatus, ICalendarProperty, ICalendarStatus,
    ICalendarValue,
};
use chrono::{DateTime, Utc};
use letter_core::{Address, Attendance, CalendarMethod, MeetingNote};
use mail_parser::MessagePart;

use super::calendar::{MAX_EVENTS, MAX_PEOPLE, method_of, person, value_of, words_of};

/// Adds a note for each event, without those that are there already.
pub(super) fn add(part: &MessagePart<'_>, calendars: &[ICalendar], notes: &mut Vec<MeetingNote>) {
    for calendar in calendars {
        let method = method_of(calendar, part);
        let events = calendar
            .components
            .iter()
            .filter(|component| component.component_type == ICalendarComponentType::VEvent);
        for event in events {
            if notes.len() == MAX_EVENTS {
                return;
            }
            let note = note(event, method);
            // Without a name it cannot be told from any other.
            if !note.uid.is_empty() && !notes.contains(&note) {
                notes.push(note);
            }
        }
    }
}

fn note(event: &ICalendarComponent, method: CalendarMethod) -> MeetingNote {
    let is_cancelled = event.status() == Some(&ICalendarStatus::Cancelled);
    let organiser = event.property(&ICalendarProperty::Organizer);
    let organiser = organiser.and_then(person).map(|person| person.email);
    MeetingNote {
        method: match method {
            CalendarMethod::Request if is_cancelled => CalendarMethod::Cancel,
            method => method,
        },
        uid: words_of(event, &ICalendarProperty::Uid),
        occurrence: occurrence(event),
        sequence: sequence_of(event),
        written_at: written_at(event),
        organiser: organiser.unwrap_or_default().to_lowercase(),
        answers: match method {
            CalendarMethod::Reply => answers(event),
            _ => Vec::new(),
        },
    }
}

/// Zero when it is missing or no number.
pub(super) fn sequence_of(event: &ICalendarComponent) -> u32 {
    value_of(event, &ICalendarProperty::Sequence)
        .and_then(ICalendarValue::as_integer)
        .and_then(|number| u32::try_from(number).ok())
        .unwrap_or_default()
}

fn occurrence(event: &ICalendarComponent) -> Option<String> {
    let given = value_of(event, &ICalendarProperty::RecurrenceId)?;
    let Some(date) = given.as_partial_date_time() else {
        return Some(words_of(event, &ICalendarProperty::RecurrenceId));
    };
    let local = date.to_date_time()?.date_time;
    Some(local.format("%Y-%m-%d %H:%M").to_string())
}

/// The format allows only UTC here.
fn written_at(event: &ICalendarComponent) -> Option<DateTime<Utc>> {
    let stamp = value_of(event, &ICalendarProperty::Dtstamp)?.as_partial_date_time()?;
    Some(stamp.to_date_time()?.date_time.and_utc())
}

fn answers(event: &ICalendarComponent) -> Vec<(Address, Attendance)> {
    let attendees = event.properties(&ICalendarProperty::Attendee);
    let answers = attendees.filter_map(|attendee| {
        let status = attendee.parameter(&ICalendarParameterName::Partstat)?;
        let ICalendarParameterValue::Partstat(status) = status else {
            return None;
        };
        let attendance = match status {
            ICalendarParticipationStatus::Accepted => Attendance::Accepted,
            ICalendarParticipationStatus::Tentative => Attendance::Tentative,
            ICalendarParticipationStatus::Declined => Attendance::Declined,
            _ => return None,
        };
        Some((person(attendee)?, attendance))
    });
    answers.take(MAX_PEOPLE).collect()
}
