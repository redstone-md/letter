//! `text/calendar` parts, read once for the rules and the card.

use calcard::{
    Entry, Parser,
    common::timezone::Tz,
    icalendar::{
        ICalendar, ICalendarComponent, ICalendarComponentType, ICalendarEntry, ICalendarMethod,
        ICalendarParameterName, ICalendarProperty, ICalendarStatus, ICalendarValue,
        timezone::TzResolver,
    },
};
use chrono::{DateTime, NaiveDateTime, TimeDelta, TimeZone, Utc};
use letter_core::{Address, CalendarMethod, CalendarPart, CalendarTime, Gap};
use mail_parser::{MessagePart, MessageRef};

use super::{charset, files::media_type, reading::Reading, tidy::one_line};

/// An invitation is far smaller, also with a picture inside.
const MAX_BYTES: usize = 1024 * 1024;
const MAX_PARTS: usize = 5;
const MAX_EVENTS: usize = 20;
const MAX_PEOPLE: usize = 500;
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
) -> Vec<CalendarPart> {
    let parts = reading.take(message.parts().filter(is_calendar), MAX_PARTS);
    let mut events: Vec<CalendarPart> = Vec::new();
    for part in parts {
        let found = Invitation::read(&part).unwrap_or_default();
        if found.is_empty() && reads_all {
            reading.miss(Gap::BrokenCalendar);
        }
        for event in found {
            if !events.contains(&event) {
                events.push(event);
            }
        }
    }
    reading.take(events, MAX_EVENTS)
}

struct Invitation<'c> {
    method: CalendarMethod,
    zones: TzResolver<&'c str>,
}

impl Invitation<'_> {
    /// `None` when the part breaks the format.
    fn read(part: &MessagePart<'_>) -> Option<Vec<CalendarPart>> {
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
        let mut events = Vec::new();
        while events.len() <= MAX_EVENTS {
            match parser.entry() {
                Entry::ICalendar(calendar) => events.extend(Self::events(&calendar, part)?),
                Entry::Eof => break,
                _ if events.is_empty() => return None,
                _ => break,
            }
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
            sequence: value_of(event, &ICalendarProperty::Sequence)
                .and_then(ICalendarValue::as_integer)
                .and_then(|number| u32::try_from(number).ok())
                .unwrap_or_default(),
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

/// A time zone as the sender named it, with its rules when it is known.
struct Zone {
    name: String,
    rules: Option<Tz>,
}

impl Zone {
    fn utc() -> Self {
        Self {
            name: "UTC".into(),
            rules: Some(Tz::UTC),
        }
    }

    fn time(zone: Option<Self>, local: NaiveDateTime, is_whole_day: bool) -> CalendarTime {
        let rules = zone.as_ref().and_then(|zone| zone.rules);
        CalendarTime {
            at: rules.and_then(|rules| moment(rules, local)),
            written: written(local, is_whole_day),
            zone: match (rules, zone) {
                (Some(Tz::Tz(known)), _) => known.name().to_owned(),
                (_, Some(zone)) => zone.name,
                (_, None) => String::new(),
            },
            is_whole_day,
        }
    }
}

fn written(local: NaiveDateTime, is_whole_day: bool) -> String {
    let form = if is_whole_day {
        "%Y-%m-%d"
    } else {
        "%Y-%m-%d %H:%M"
    };
    local.format(form).to_string()
}

/// A time that the clock change repeats means its first occurrence; one that it
/// skips is moved forward by the hour that is missing.
fn moment(zone: Tz, local: NaiveDateTime) -> Option<DateTime<Utc>> {
    if zone.is_floating() {
        return None;
    }
    let in_zone = |local: NaiveDateTime| zone.from_local_datetime(&local).earliest();
    in_zone(local)
        .or_else(|| in_zone(local.checked_add_signed(TimeDelta::hours(1))?))
        .map(|time| time.with_timezone(&Utc))
}

fn method_of(calendar: &ICalendar, part: &MessagePart<'_>) -> CalendarMethod {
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

fn value_of<'c>(
    component: &'c ICalendarComponent,
    property: &ICalendarProperty,
) -> Option<&'c ICalendarValue> {
    component.property(property)?.values.first()
}

fn words_of(component: &ICalendarComponent, property: &ICalendarProperty) -> String {
    let words = match value_of(component, property) {
        Some(ICalendarValue::RecurrenceRule(rule)) => rule.to_string(),
        Some(value) => value.as_text().unwrap_or_default().to_owned(),
        None => String::new(),
    };
    one_line(&words).chars().take(MAX_WORDS).collect()
}

fn person(entry: &ICalendarEntry) -> Option<Address> {
    let email = one_line(entry.calendar_address()?);
    let name = entry
        .parameter(&ICalendarParameterName::Cn)
        .and_then(|name| name.as_text())
        .unwrap_or_default();
    Some(Address::new(one_line(name), email))
}
