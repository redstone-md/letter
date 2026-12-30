//! Answers to invitations: iTIP (RFC 5546) in mail (RFC 6047).

use calcard::{
    common::PartialDateTime,
    icalendar::{
        ICalendar, ICalendarComponent, ICalendarComponentType, ICalendarEntry, ICalendarMethod,
        ICalendarParameter, ICalendarParticipationStatus, ICalendarProperty, ICalendarStatus,
        ICalendarValue,
    },
};
use chrono::{DateTime, Utc};
use letter_accounts::{Account, Identity};
use letter_core::{Attendance, MessageContent};
use lettre::message::{MultiPart, SinglePart, header::ContentType};

use super::invalid;
use crate::domain::error::MailError;

const PRODUCT: &str = "-//Letter//Letter//EN";
/// An invitation may contain anything; the answer repeats only a little.
const MAX_EVENTS: usize = 20;
const MAX_ZONES: usize = 10;
const MAX_TITLE: usize = 1000;

/// An answer as a calendar.
pub(crate) struct Reply<'r> {
    pub invitation: &'r ICalendar,
    pub identity: &'r Identity,
    pub attendance: Attendance,
    pub now: DateTime<Utc>,
}

impl Reply<'_> {
    /// The words for people beside the answer for programs.
    pub fn beside(&self, text: &str) -> Result<MultiPart, MailError> {
        let kind = "text/calendar; charset=UTF-8; method=REPLY";
        let kind = ContentType::parse(kind).map_err(invalid)?;
        Ok(MultiPart::alternative()
            .singlepart(SinglePart::plain(text.to_owned()))
            .singlepart(
                SinglePart::builder()
                    .header(kind)
                    .body(self.calendar().to_string()),
            ))
    }

    fn calendar(&self) -> ICalendar {
        let mut calendar = ICalendar::default();
        let mut root = ICalendarComponent::new(ICalendarComponentType::VCalendar);
        root.add_property(ICalendarProperty::Prodid, PRODUCT);
        root.add_property(ICalendarProperty::Version, "2.0");
        root.add_property(ICalendarProperty::Method, ICalendarMethod::Reply);
        calendar.components.push(root);
        for event in self.answered() {
            let place = calendar.components.len() as u32;
            calendar.components[0].component_ids.push(place);
            calendar.components.push(self.event(event));
        }
        let components = &self.invitation.components;
        let zones = components
            .iter()
            .filter(|component| component.component_type == ICalendarComponentType::VTimezone);
        if calendar.components.len() > 1 && zones.count() <= MAX_ZONES {
            calendar.copy_timezones(self.invitation);
        }
        calendar
    }

    /// The series, or the single dates of an invitation to those alone.
    fn answered(&self) -> impl Iterator<Item = &ICalendarComponent> {
        let events = || {
            self.invitation.components.iter().filter(|component| {
                component.component_type == ICalendarComponentType::VEvent
                    && component.status() != Some(&ICalendarStatus::Cancelled)
            })
        };
        let has_series = events().any(|event| !event.is_recurrence_override());
        events()
            .filter(move |event| !has_series || !event.is_recurrence_override())
            .take(MAX_EVENTS)
    }

    fn event(&self, asked: &ICalendarComponent) -> ICalendarComponent {
        let mut event = ICalendarComponent::new(ICalendarComponentType::VEvent);
        event.add_dtstamp(PartialDateTime::from_utc_timestamp(self.now.timestamp()));
        // The organiser finds the meeting by the first four.
        let repeated = [
            ICalendarProperty::Uid,
            ICalendarProperty::Sequence,
            ICalendarProperty::RecurrenceId,
            ICalendarProperty::Organizer,
            ICalendarProperty::Dtstart,
            ICalendarProperty::Dtend,
            ICalendarProperty::Duration,
        ];
        event.entries.extend(
            repeated
                .iter()
                .filter_map(|name| asked.property(name))
                .cloned(),
        );
        let title = asked
            .property(&ICalendarProperty::Summary)
            .and_then(|title| title.values.first())
            .and_then(ICalendarValue::as_text);
        if let Some(title) = title {
            let title: String = title.chars().take(MAX_TITLE).collect();
            event.add_property(ICalendarProperty::Summary, title);
        }
        event.entries.push(self.attendee());
        event
    }

    fn attendee(&self) -> ICalendarEntry {
        let status = match self.attendance {
            Attendance::Accepted => ICalendarParticipationStatus::Accepted,
            Attendance::Tentative => ICalendarParticipationStatus::Tentative,
            Attendance::Declined => ICalendarParticipationStatus::Declined,
        };
        let entry = ICalendarEntry::new(ICalendarProperty::Attendee)
            .with_param(ICalendarParameter::partstat(status));
        let entry = match self.identity.name.is_empty() {
            true => entry,
            false => entry.with_param(ICalendarParameter::cn(self.identity.name.clone())),
        };
        entry.with_value(format!("mailto:{}", self.identity.email))
    }
}

/// Which of the user's addresses was invited. One that is only an alias of a
/// mailing list stands in no list of guests; then the address that got the mail
/// answers.
pub(crate) fn invited(account: &Account, content: &MessageContent) -> Identity {
    let guests = content.calendar.iter().flat_map(|event| &event.attendees);
    let guests: Vec<Identity> = guests
        .filter_map(|guest| account.identity_of(&guest.email))
        .collect();
    let mut got = content
        .delivered_to
        .iter()
        .filter_map(|address| account.identity_of(address));
    let both = guests.iter().find(|guest| {
        content
            .delivered_to
            .iter()
            .any(|to| to.eq_ignore_ascii_case(&guest.email))
    });
    both.or(guests.first())
        .cloned()
        .or_else(|| got.next())
        .unwrap_or_else(|| account.main_identity())
}
