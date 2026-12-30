use letter_core::{Attendance, Standing};
use letter_mail::{FolderRole, MeetingState};

use super::office::{INVITED, Notice, Office};

#[test]
fn a_changed_meeting_knows_what_it_was() {
    let office = Office::new();
    let first = office.receive(&Notice::new("REQUEST", 0, 10).raw());
    assert_eq!(office.meeting(first).state, MeetingState::Current);
    let second = office.receive(&Notice::new("REQUEST", 1, 11).raw());

    assert_eq!(
        office.meeting(first).state,
        MeetingState::Replaced { by: second }
    );
    assert_eq!(
        office.meeting(second).state,
        MeetingState::Changed { from: first }
    );
}

#[test]
fn a_cancelled_meeting_is_over_until_it_is_called_again() {
    let office = Office::new();
    let first = office.receive(&Notice::new("REQUEST", 0, 10).raw());
    let cancelled = office.receive(&Notice::new("CANCEL", 1, 11).raw());
    let over = MeetingState::Cancelled { by: cancelled };
    assert_eq!(office.meeting(first).state, over);
    assert_eq!(office.meeting(cancelled).state, over);

    let again = office.receive(&Notice::new("REQUEST", 2, 12).raw());
    assert_eq!(
        office.meeting(first).state,
        MeetingState::Replaced { by: again }
    );
}

#[test]
fn a_stranger_cannot_cancel_a_meeting() {
    let office = Office::new();
    let first = office.receive(&Notice::new("REQUEST", 0, 10).raw());
    let mut notice = Notice::new("CANCEL", 9, 11);
    notice.from = "stranger@example.net";
    office.receive(&notice.raw());

    assert_eq!(office.meeting(first).state, MeetingState::Current);
}

#[test]
fn a_change_is_proven_as_well_as_what_it_changes() {
    let office = Office::new();
    let first = office.receive(&Notice::new("REQUEST", 0, 10).raw());
    office.judge(first, Standing::Proven);
    let mut claims = Vec::new();
    for (method, sequence, standing) in [
        ("CANCEL", 9, Standing::Contradicted),
        ("REQUEST", 4_000_000_000, Standing::NotConfirmed),
    ] {
        let forged = office.receive(&Notice::new(method, sequence, 11).raw());
        office.judge(forged, standing);
        claims.insert(0, forged);
    }

    let meeting = office.meeting(first);
    assert_eq!(meeting.state, MeetingState::Current);
    claims.sort_by_key(|id| std::cmp::Reverse(id.0));
    assert_eq!(meeting.claims, claims);
    assert!(office.answer(first, Attendance::Accepted).is_ok());
    // The forged message itself does not claim to have changed anything.
    let forged = office.meeting(claims[0]);
    assert_eq!(forged.standing, Standing::NotConfirmed);
    assert_eq!(forged.disputes, Some(first));

    let genuine = office.receive(&Notice::new("REQUEST", 1, 12).raw());
    office.judge(genuine, Standing::Proven);
    let by = MeetingState::Replaced { by: genuine };
    assert_eq!(office.meeting(first).state, by);
}

#[test]
fn without_any_proof_only_a_contradicted_change_is_left_out() {
    let office = Office::new();
    let first = office.receive(&Notice::new("REQUEST", 0, 10).raw());
    let forged = office.receive(&Notice::new("CANCEL", 9, 11).raw());
    office.judge(forged, Standing::Contradicted);
    assert_eq!(office.meeting(first).state, MeetingState::Current);
    assert_eq!(office.meeting(first).claims, [forged]);
}

#[test]
fn a_cancelled_date_does_not_end_the_series() {
    let office = Office::new();
    let series = office.receive(&Notice::new("REQUEST", 0, 10).raw());
    let mut notice = Notice::new("CANCEL", 1, 11);
    notice.event += "RECURRENCE-ID;TZID=Office:20270114T100000\r\n";
    let date = office.receive(&notice.raw());

    let meeting = office.meeting(series);
    assert_eq!(meeting.state, MeetingState::Current);
    assert_eq!(meeting.single_dates, [date]);
}

#[test]
fn guests_answer_only_for_themselves_and_the_last_word_counts() {
    let office = Office::new();
    let own = Notice::new("REQUEST", 0, 8).raw();
    let own = office.receive(&own);
    let reply = |from, hour, who: &str, how: &str| {
        let mut notice = Notice::new("REPLY", 0, hour);
        notice.from = from;
        notice.event = format!("ATTENDEE;PARTSTAT={how}:mailto:{who}\r\n");
        office.receive(&notice.raw());
    };
    reply("guest@example.com", 9, "guest@example.com", "ACCEPTED");
    reply("guest@example.com", 11, "Guest@example.com", "DECLINED");
    reply("stranger@example.net", 12, INVITED, "ACCEPTED");

    let meeting = office.meeting(own);
    assert_eq!(meeting.own_answer, None);
    let [(guest, attendance)] = meeting.guests.as_slice() else {
        panic!("{:?}", meeting.guests);
    };
    assert_eq!(guest.email.to_lowercase(), "guest@example.com");
    assert_eq!(*attendance, Attendance::Declined);
}

/// Gmail shows one mail in two folders, and the analysis is stored once.
#[test]
fn every_copy_of_a_mail_has_the_standing_of_its_sender() {
    let office = Office::new();
    let raw = Notice::new("REQUEST", 0, 10).raw();
    let first = office.receive(&raw);
    let copy = office.add(FolderRole::Archive, raw.as_bytes());
    office.judge(first, Standing::Proven);
    let forged = office.receive(&Notice::new("CANCEL", 9, 11).raw());
    office.judge(forged, Standing::NotConfirmed);

    for id in [first, copy] {
        let meeting = office.meeting(id);
        assert_eq!(meeting.standing, Standing::Proven);
        assert_eq!(meeting.state, MeetingState::Current);
    }
}
