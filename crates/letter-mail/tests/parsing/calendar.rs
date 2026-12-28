use letter_core::{Address, CalendarMethod, CalendarPart, Gap};

use super::{message, parts};

const START: &str = "DTSTART;TZID=Europe/Prague:20270107T100000";

fn invitation(method: &str, time: &str, rest: &str) -> String {
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nMETHOD:{method}\r\nBEGIN:VEVENT\r\nUID:42@example.com\r\n\
         SEQUENCE:3\r\nSUMMARY:Plan\\, part 2\r\nLOCATION:Board room\r\n{time}\r\n{rest}\
         ORGANIZER;CN=\"Dvořáková, M.\":MAILTO:md@example.com\r\n\
         ATTENDEE;PARTSTAT=NEEDS-ACTION:mailto:me@example.com\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
    )
}

fn events(calendar: &str) -> Vec<CalendarPart> {
    message("text/calendar; charset=utf-8", calendar)
        .content
        .calendar
}

#[test]
fn an_invitation_is_read_once_with_its_zone() {
    let part = format!(
        "Content-Type: text/calendar; charset=utf-8; method=REQUEST\r\n\r\n{}",
        invitation(
            "REQUEST",
            START,
            "DURATION:PT45M\r\nRRULE:FREQ=WEEKLY;COUNT=10\r\n"
        )
    );
    let file = part.replace("text/calendar", "application/ics; name=invite.ics");
    let text = "Content-Type: text/plain\r\n\r\nYou are invited";

    let content = message("multipart/mixed; boundary=b", parts(&[text, &part, &file])).content;

    let [event] = content.calendar.as_slice() else {
        panic!("{:?}", content.calendar);
    };
    assert!(content.gaps.is_empty());
    assert_eq!(event.method, CalendarMethod::Request);
    assert_eq!((event.uid.as_str(), event.sequence), ("42@example.com", 3));
    assert_eq!(
        (event.title.as_str(), event.location.as_str()),
        ("Plan, part 2", "Board room")
    );
    assert_eq!(
        event.organiser,
        Some(Address::new("Dvořáková, M.", "md@example.com"))
    );
    assert_eq!(event.attendees[0].email, "me@example.com");
    assert_eq!(event.recurrence, "FREQ=WEEKLY;COUNT=10");
    let starts = event.starts.as_ref().expect("a start");
    assert_eq!(starts.at, "2027-01-07T09:00:00Z".parse().ok());
    assert_eq!(
        (starts.written.as_str(), starts.zone.as_str()),
        ("2027-01-07 10:00", "Europe/Prague")
    );
    let ends = event.ends.as_ref().expect("an end");
    assert_eq!(ends.at, "2027-01-07T09:45:00Z".parse().ok());
    assert_eq!(ends.written, "2027-01-07 10:45");
}

#[test]
fn zones_are_known_by_other_names_or_stay_as_written() {
    for (time, at, zone) in [
        (
            "DTSTART:20270107T090000Z",
            Some("2027-01-07T09:00:00Z"),
            "UTC",
        ),
        (
            "DTSTART;TZID=Central Europe Standard Time:20270107T100000",
            Some("2027-01-07T09:00:00Z"),
            "Europe/Budapest",
        ),
        (
            "DTSTART;TZID=Board room time:20270107T100000",
            None,
            "Board room time",
        ),
        ("DTSTART:20270107T100000", None, ""),
        // The clock skips this half hour.
        (
            "DTSTART;TZID=Europe/Prague:20270328T023000",
            Some("2027-03-28T01:30:00Z"),
            "Europe/Prague",
        ),
    ] {
        let events = events(&invitation("REQUEST", time, ""));
        let starts = events[0].starts.as_ref().expect("a start");
        assert_eq!(starts.at, at.and_then(|at| at.parse().ok()), "{time}");
        assert_eq!(starts.zone, zone);
    }
    let day = events(&invitation("REQUEST", "DTSTART;VALUE=DATE:20270107", ""));
    let starts = day[0].starts.as_ref().expect("a start");
    assert!(starts.is_whole_day && starts.at.is_none());
    assert_eq!(starts.written, "2027-01-07");
}

#[test]
fn a_cancellation_is_recognised() {
    for calendar in [
        invitation("CANCEL", "", ""),
        invitation("REQUEST", START, "STATUS:CANCELLED\r\n"),
    ] {
        assert_eq!(events(&calendar)[0].method, CalendarMethod::Cancel);
    }
}

#[test]
fn a_broken_invitation_is_a_file_that_was_not_read() {
    let whole = invitation("REQUEST", START, "");
    for broken in [
        &whole[..whole.len() / 2],
        "BEGIN:VCALENDAR\r\nEND:VCALENDAR",
        "no calendar",
        &invitation("REQUEST", "DTSTART:tomorrow", ""),
    ] {
        let content = message("text/calendar; name=invite.ics", broken).content;

        assert!(content.calendar.is_empty());
        assert!(content.gaps.contains(&Gap::BrokenCalendar), "{broken}");
        assert_eq!(content.attachments[0].name, "invite.ics");
    }
}
