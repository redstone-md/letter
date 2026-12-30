use letter_core::{Attendance, CalendarMethod};
use letter_mail::{AnswerError, FolderRole, MimeParser, ReadStage};

use super::office::{INVITED, Notice, ORGANISER, Office};

/// The lines of the calendar in an answer, without their folding.
fn calendar_of(raw: &[u8]) -> String {
    let parsed = mail_parser::MessageParser::default()
        .parse(raw)
        .expect("a message");
    let mut parts = parsed.parts().map(|part| part.decoded().into_owned());
    let calendar = parts.find(|part| part.starts_with(b"BEGIN:VCALENDAR"));
    String::from_utf8_lossy(&calendar.expect("a calendar")).replace("\r\n ", "")
}

#[test]
fn an_answer_goes_from_the_invited_address_to_the_organiser() {
    let office = Office::new();
    let mut notice = Notice::new("REQUEST", 3, 10);
    notice.event += "ATTENDEE;PARTSTAT=ACCEPTED:mailto:guest@example.com\r\n\
                     RRULE:FREQ=WEEKLY;COUNT=10\r\n";
    let id = office.receive(&notice.raw());

    let mail = office.answer(id, Attendance::Tentative).expect("an answer");

    assert_eq!(mail.sender, INVITED);
    assert_eq!(mail.recipients, [ORGANISER]);
    let raw = String::from_utf8_lossy(&mail.raw);
    let named = format!("In-Reply-To: <REQUEST-3-10-{ORGANISER}>");
    assert!(raw.contains(&named), "{raw}");
    assert!(raw.contains("method=REPLY"), "{raw}");
    let calendar = calendar_of(&mail.raw);
    for line in [
        "METHOD:REPLY",
        "UID:42@example.com",
        "SEQUENCE:3",
        "SUMMARY:Porada\\, část 2",
        "BEGIN:VTIMEZONE",
        "DTSTART;TZID=Office:20270107T100000",
    ] {
        assert!(calendar.contains(line), "{line} is missing in {calendar}");
    }
    assert_eq!(calendar.matches("\nATTENDEE").count(), 1);
    assert!(calendar.contains("PARTSTAT=TENTATIVE"), "{calendar}");
    // Other programs, and Letter itself, read what was written.
    let read = MimeParser
        .parse(&mail.raw, None, ReadStage::Complete)
        .expect("a message");
    let [note] = read.content.meetings.as_slice() else {
        panic!("{:?}", read.content.meetings);
    };
    assert_eq!(note.method, CalendarMethod::Reply);
    assert_eq!(note.answers[0].0.email, INVITED);
    assert_eq!(note.answers[0].1, Attendance::Tentative);
    assert!(read.body.contains("Přijdu."));
}

#[test]
fn a_sent_answer_is_known_until_the_meeting_changes() {
    let office = Office::new();
    let first = office.receive(&Notice::new("REQUEST", 0, 10).raw());
    let mail = office
        .answer(first, Attendance::Declined)
        .expect("an answer");
    assert_eq!(office.meeting(first).own_answer, None);

    office.add(FolderRole::Sent, &mail.raw);
    assert_eq!(office.meeting(first).own_answer, Some(Attendance::Declined));

    let changed = office.receive(&Notice::new("REQUEST", 1, 12).raw());
    assert_eq!(office.meeting(changed).own_answer, None);
}

#[test]
fn an_answer_that_makes_no_sense_is_refused() {
    let office = Office::new();
    let mut own = Notice::new("REQUEST", 0, 10);
    own.event.clear();
    let own = own.raw().replace(ORGANISER, "me@example.org");
    let own = office.receive(&own);
    let nobody = Notice::new("REQUEST", 0, 11).raw();
    let nobody = nobody.replace("ORGANIZER;", "X-ORGANIZER;");
    let nobody = office.receive(&nobody.replace("42@", "43@"));
    let published = office.receive(&Notice::new("PUBLISH", 0, 12).raw().replace("42@", "44@"));

    let refused = |id| {
        office
            .answer(id, Attendance::Accepted)
            .expect_err("no answer")
    };
    assert!(matches!(refused(own), AnswerError::IsOrganiser));
    assert!(matches!(refused(nobody), AnswerError::NoOrganiser));
    assert!(matches!(refused(published), AnswerError::NotAsked));
}

#[test]
fn an_old_version_of_an_invitation_is_not_answered() {
    let office = Office::new();
    let first = office.receive(&Notice::new("REQUEST", 0, 10).raw());
    let second = office.receive(&Notice::new("REQUEST", 1, 11).raw());
    let refused = office.answer(first, Attendance::Accepted);
    assert!(matches!(refused, Err(AnswerError::Replaced { by }) if by == second));

    let cancelled = office.receive(&Notice::new("CANCEL", 2, 12).raw());
    let refused = office.answer(second, Attendance::Accepted);
    assert!(matches!(refused, Err(AnswerError::Cancelled { by }) if by == cancelled));
}

#[test]
fn a_hostile_invitation_gets_a_small_answer_in_time() {
    let office = Office::new();
    let mut notice = Notice::new("REQUEST", 0, 10);
    notice.event += &format!(
        "ATTENDEE:mailto:x@example.com\r\nCOMMENT:{}\r\n",
        "y".repeat(5000)
    )
    .repeat(100);
    let zone = "BEGIN:VTIMEZONE\r\nTZID:Z\r\nEND:VTIMEZONE\r\n";
    let raw = notice.raw().replace(
        "SUMMARY:",
        &format!("SUMMARY:{}\\nATTACH:file:///etc/passwd", "t".repeat(50_000)),
    );
    let raw = raw.replace("BEGIN:VEVENT", &(zone.repeat(5000) + "BEGIN:VEVENT"));
    let start = std::time::Instant::now();
    let id = office.receive(&raw);

    let mail = office.answer(id, Attendance::Accepted).expect("an answer");

    assert!(start.elapsed() < std::time::Duration::from_secs(5));
    assert!(mail.raw.len() < 10_000, "{}", mail.raw.len());
    let calendar = calendar_of(&mail.raw);
    assert!(!calendar.contains("\nATTACH") && !calendar.contains("COMMENT"));
}
