//! Invitations in the archive: one that was moved, and one that was called off.

use chrono::{DateTime, TimeDelta, Utc};
use letter_mail::{Address, FolderRole};
use rust_i18n::t;

use super::{Mail, post::Envelope, world::ADDRESSES};

const ORGANISER: (&str, &str) = ("Aigul Serikova", "aigul@studio.example");
/// The studio is on a trip, so the times read differently here.
const ZONE: &str = "Asia/Tokyo";

/// One version of a meeting.
struct Version {
    name: &'static str,
    uid: &'static str,
    title: &'static str,
    method: &'static str,
    sequence: u32,
    in_days: i64,
    hour: u32,
    hours_ago: i64,
}

const VERSIONS: [Version; 4] = [
    Version {
        name: "meeting",
        uid: "layout",
        title: "demo.meeting.layout",
        method: "REQUEST",
        sequence: 0,
        in_days: 6,
        hour: 17,
        hours_ago: 80,
    },
    Version {
        name: "meeting-moved",
        uid: "layout",
        title: "demo.meeting.layout",
        method: "REQUEST",
        sequence: 1,
        in_days: 7,
        hour: 18,
        hours_ago: 56,
    },
    Version {
        name: "fair",
        uid: "fair",
        title: "demo.meeting.fair",
        method: "REQUEST",
        sequence: 0,
        in_days: 9,
        hour: 19,
        hours_ago: 100,
    },
    Version {
        name: "fair-off",
        uid: "fair",
        title: "demo.meeting.fair",
        method: "CANCEL",
        sequence: 1,
        in_days: 9,
        hour: 19,
        hours_ago: 57,
    },
];

pub(super) fn mails(now: DateTime<Utc>) -> impl Iterator<Item = Mail> {
    VERSIONS.iter().map(move |version| version.mail(now))
}

impl Version {
    fn mail(&self, now: DateTime<Utc>) -> Mail {
        let account = ADDRESSES[0];
        let at = now - TimeDelta::hours(self.hours_ago);
        let title = t!(self.title);
        let subject = match self.method {
            "CANCEL" => t!("demo.meeting.called_off", title = title),
            _ => t!("demo.meeting.invitation", title = title),
        };
        let (name, email) = ORGANISER;
        let envelope = Envelope {
            name: self.name,
            from: Address::new(name, email),
            to: account,
            subject: &subject,
            at,
            answers: None,
            is_proven: Some(true),
            is_newsletter: false,
        };
        Mail {
            name: self.name.to_owned(),
            account,
            role: FolderRole::Archive,
            at,
            seen: true,
            raw: envelope.with(
                &format!(
                    "MIME-Version: 1.0\r\n\
                     Content-Type: text/calendar; charset=utf-8; method={}\r\n\
                     Content-Transfer-Encoding: 8bit\r\n\r\n{}",
                    self.method,
                    self.calendar(now, &title, account),
                ),
                &[],
            ),
        }
    }

    fn calendar(&self, now: DateTime<Utc>, title: &str, account: &str) -> String {
        let day = (now + TimeDelta::days(self.in_days)).format("%Y%m%d");
        let stamp = (now - TimeDelta::hours(self.hours_ago)).format("%Y%m%dT%H%M%SZ");
        let place = t!("demo.meeting.place");
        let (name, email) = ORGANISER;
        [
            "BEGIN:VCALENDAR".to_owned(),
            "VERSION:2.0".to_owned(),
            "PRODID:-//Studio//Calendar//EN".to_owned(),
            format!("METHOD:{}", self.method),
            "BEGIN:VEVENT".to_owned(),
            format!("UID:{}@studio.example", self.uid),
            format!("SEQUENCE:{}", self.sequence),
            format!("DTSTAMP:{stamp}"),
            format!("DTSTART;TZID={ZONE}:{day}T{:02}0000", self.hour),
            format!("DTEND;TZID={ZONE}:{day}T{:02}4500", self.hour),
            format!("SUMMARY:{title}"),
            format!("LOCATION:{place}"),
            format!("ORGANIZER;CN={name}:mailto:{email}"),
            format!("ATTENDEE;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:{account}"),
            "END:VEVENT".to_owned(),
            "END:VCALENDAR".to_owned(),
        ]
        .join("\r\n")
    }
}
