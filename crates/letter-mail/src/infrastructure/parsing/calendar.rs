//! `text/calendar` parts, read once for the rules and the card.

use calcard::{
    Entry, Parser,
    icalendar::{
        ICalendar, ICalendarComponent, ICalendarComponentType, ICalendarEntry, ICalendarMethod,
        ICalendarParameterName, ICalendarProperty, ICalendarStatus, ICalendarValue,
        timezone::TzResolver,
    },
};
use letter_core::{Address, CalendarMethod, CalendarPart, CalendarTime, Gap, MeetingNote};
use mail_parser::{MessagePart, MessageRef};

use super::{
    calendar_time::{Zone, written},
    charset,
    files::media_type,
    meeting_notes::{self as notes, sequence_of},
    reading::Reading,
    tidy::one_line,
};

/// An invitation is far smaller, also with a picture inside.
const MAX_BYTES: usize = 1024 * 1024;
const MAX_PARTS: usize = 5;
pub(super) const MAX_EVENTS: usize = 20;
/// Parts of one file; they stand one after another in it.
const MAX_CALENDARS: usize = 20;
pub(super) const MAX_PEOPLE: usize = 500;
const MAX_WORDS: usize = 1000;

pub(super) fn is_calendar(part: &MessagePart<'_>) -> bool {
    matches!(
        media_type(part).as_str(),
        "text/calendar" | "application/ics"
    )
}

/// The events of a message. Most programs send the same one twice, in the text
/// and as a file. `reads_all` is false while parts of the message are missing,
/// which would make every event look broken.
pub(super) fn calendar_of(
    message: MessageRef<'_>,
    reads_all: bool,
    reading: &mut Reading,
) -> (Vec<CalendarPart>, Vec<MeetingNote>) {
    let parts = reading.take(message.parts().filter(is_calendar), MAX_PARTS);
    let mut events: Vec<CalendarPart> = Vec::new();
    let mut notes = Vec::new();
    for part in parts {
        let calendars = calendars(&part).unwrap_or_default();
        let found = Invitation::read(&part, &calendars).unwrap_or_default();
        if !found.is_empty() {
            notes::add(&part, &calendars, &mut notes);
        }
        if found.is_empty() && reads_all {
            reading.miss(Gap::BrokenCalendar);
        }
        for event in found {
            if !events.contains(&event) {
                events.push(event);
            }
        }
    }
    (reading.take(events, MAX_EVENTS), notes)
}

/// The first calendar that asks for an answer.
pub(super) fn invitation_in(message: MessageRef<'_>) -> Option<ICalendar> {
    let parts = message.parts().filter(is_calendar).take(MAX_PARTS);
    let mut asking = parts.flat_map(|part| {
        let mut calendars = calendars(&part).unwrap_or_default();
        calendars.retain(|calendar| method_of(calendar, &part) == CalendarMethod::Request);
        calendars
    });
    asking.next()
}

/// `None` when the part breaks the format.
pub(super) fn calendars(part: &MessagePart<'_>) -> Option<Vec<ICalendar>> {
    let bytes = part.decoded();
    if bytes.len() > MAX_BYTES {
        return None;
    }
    let text = charset::decode(&bytes, charset::declared_in(part));
    // The parser accepts an event without its end; it may miss anything.
    if !text.to_ascii_uppercase().contains("END:VCALENDAR") {
        return None;
    }
    let mut parser = Parser::new(text.trim_start());
    let mut calendars = Vec::new();
    while calendars.len() < MAX_CALENDARS {
        match parser.entry() {
            Entry::ICalendar(calendar) => calendars.push(calendar),
            Entry::Eof => break,
            _ if calendars.is_empty() => return None,
            _ => break,
        }
    }
    Some(calendars)
}

struct Invitation<'c> {
    method: CalendarMethod,
    zones: TzResolver<&'c str>,
}

impl Invitation<'_> {
    /// `None` when an event breaks the format.
    fn read(part: &MessagePart<'_>, calendars: &[ICalendar]) -> Option<Vec<CalendarPart>> {
        let mut events = Vec::new();
        for calendar in calendars {
            events.extend(Self::events(calendar, part)?);
        }
        Some(events)
    }

    fn events(calendar: &ICalendar, part: &MessagePart<'_>) -> Option<Vec<CalendarPart>> {
        let invitation = Invitation {
            method: method_of(calendar, part),
            zones: calendar.build_tz_resolver(),
        };
        let events = || {
            calendar
                .components
                .iter()
                .filter(|component| component.component_type == ICalendarComponentType::VEvent)
        };
        // Changed dates of a series follow the series itself.
        let is_change = |event: &&ICalendarComponent| event.is_recurrence_override();
        let has_series = events().any(|event| !is_change(&event));
        events()
            .filter(|event| !has_series || !is_change(event))
            .take(MAX_EVENTS + 1)
            .map(|event| invitation.event(event))
            .collect()
    }

    fn event(&self, event: &ICalendarComponent) -> Option<CalendarPart> {
        let words = |property| words_of(event, &property);
        let starts = self.time(event, &ICalendarProperty::Dtstart);
        // An answer or a cancellation may name the event alone.
        if starts.is_none() && self.method == CalendarMethod::Request {
            return None;
        }
        let is_cancelled = event.status() == Some(&ICalendarStatus::Cancelled);
        Some(CalendarPart {
            method: match self.method {
                CalendarMethod::Request if is_cancelled => CalendarMethod::Cancel,
                method => method,
            },
            uid: words(ICalendarProperty::Uid),
            sequence: sequence_of(event),
            title: words(ICalendarProperty::Summary),
            location: words(ICalendarProperty::Location),
            organiser: event
                .property(&ICalendarProperty::Organizer)
                .and_then(person),
            attendees: event
                .properties(&ICalendarProperty::Attendee)
                .filter_map(person)
                .take(MAX_PEOPLE)
                .collect(),
            ends: self
                .time(event, &ICalendarProperty::Dtend)
                .or_else(|| self.end_by_duration(event)),
            starts,
            recurrence: words(ICalendarProperty::Rrule),
        })
    }

    fn time(
        &self,
        event: &ICalendarComponent,
        property: &ICalendarProperty,
    ) -> Option<CalendarTime> {
        let entry = event.property(property)?;
        let given = entry.values.first()?.as_partial_date_time()?;
        let local = given.to_date_time()?;
        let is_whole_day = given.hour.is_none();
        let zone = if is_whole_day {
            None
        } else if local.offset.is_some() {
            Some(Zone::utc())
        } else {
            entry.tz_id().map(|name| Zone {
                name: one_line(name),
                rules: self.zones.resolve(name),
            })
        };
        Some(Zone::time(zone, local.date_time, is_whole_day))
    }

    fn end_by_duration(&self, event: &ICalendarComponent) -> Option<CalendarTime> {
        let ICalendarValue::Duration(duration) = value_of(event, &ICalendarProperty::Duration)?
        else {
            return None;
        };
        let span = duration.to_time_delta()?;
        let entry = event.property(&ICalendarProperty::Dtstart)?;
        let given = entry.values.first()?.as_partial_date_time()?;
        let starts = self.time(event, &ICalendarProperty::Dtstart)?;
        let ends = given.to_date_time()?.date_time.checked_add_signed(span)?;
        Some(CalendarTime {
            at: starts.at.and_then(|at| at.checked_add_signed(span)),
            written: written(ends, starts.is_whole_day),
            ..starts
        })
    }
}

pub(super) fn method_of(calendar: &ICalendar, part: &MessagePart<'_>) -> CalendarMethod {
    let written = calendar
        .components
        .iter()
        .find_map(|component| value_of(component, &ICalendarProperty::Method));
    if let Some(ICalendarValue::Method(method)) = written {
        return match method {
            ICalendarMethod::Request => CalendarMethod::Request,
            ICalendarMethod::Reply => CalendarMethod::Reply,
            ICalendarMethod::Cancel => CalendarMethod::Cancel,
            _ => CalendarMethod::Other,
        };
    }
    let kind = part.content_type();
    let named = kind.and_then(|kind| kind.attribute("method"));
    match named.unwrap_or_default().to_ascii_lowercase().as_str() {
        "request" => CalendarMethod::Request,
        "reply" => CalendarMethod::Reply,
        "cancel" => CalendarMethod::Cancel,
        _ => CalendarMethod::Other,
    }
}

pub(super) fn value_of<'c>(
    component: &'c ICalendarComponent,
    property: &ICalendarProperty,
) -> Option<&'c ICalendarValue> {
    component.property(property)?.values.first()
}

pub(super) fn words_of(component: &ICalendarComponent, property: &ICalendarProperty) -> String {
    let words = match value_of(component, property) {
        Some(ICalendarValue::RecurrenceRule(rule)) => rule.to_string(),
        Some(value) => value.as_text().unwrap_or_default().to_owned(),
        None => String::new(),
    };
    one_line(&words).chars().take(MAX_WORDS).collect()
}

pub(super) fn person(entry: &ICalendarEntry) -> Option<Address> {
    let email = one_line(entry.calendar_address()?);
    let name = entry
        .parameter(&ICalendarParameterName::Cn)
        .and_then(|name| name.as_text())
        .unwrap_or_default();
    Some(Address::new(one_line(name), email))
}
