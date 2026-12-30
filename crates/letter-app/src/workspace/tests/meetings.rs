//! An answer to an invitation is a letter that can be taken back.

use chrono::{TimeDelta, Utc};
use letter_core::Attendance;
use letter_mail::{FolderRole, MailScope, MeetingAnswer, MeetingState, Message};

use super::*;
use crate::session::writing::MeetingReply;

/// The newest version of the meeting that was moved.
fn invitation(session: &Session) -> Message {
    let store = &session.services.store;
    let scope = MailScope::Role {
        account: Some(session.accounts[0].id.clone()),
        role: FolderRole::Archive,
    };
    let ids = store.list(&scope, 1000).expect("the archive");
    let is_moved = |id| {
        let meeting = store.meeting(id).expect("the meeting");
        meeting.is_some_and(|it| matches!(it.state, MeetingState::Changed { .. }))
    };
    let row = ids.into_iter().find(|mail| is_moved(mail.id));
    store.message(row.expect("a moved meeting").id).expect("it")
}

#[gpui::test]
fn an_answer_waits_for_undo_and_leaves_no_trace_after_it(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle(&session, cx);
    let message = session.read_with(cx, |session, _| invitation(session));
    session.update(cx, |session, cx| {
        for attendance in [Attendance::Accepted, Attendance::Declined] {
            let reply = MeetingReply {
                attendance,
                title: "Layout".into(),
                time: "10:00".into(),
                case: None,
            };
            // The second one comes too early and does nothing.
            session.answer_meeting(&message, reply, cx);
        }
    });
    settle(&session, cx);
    session.read_with(cx, |session, _| {
        let waiting = session.services.dispatch.unsent().expect("the outbox");
        assert_eq!(waiting.len(), 1);
        let mail = &waiting[0].content.mail;
        assert_eq!(mail.recipients, ["aigul@studio.example"]);
        assert_eq!(mail.subject, "Accepted: Layout");
        let given = session.given_answer(message.id);
        assert_eq!(given, Some((Attendance::Accepted, false)));
    });

    session.update(cx, |session, cx| session.undo(cx));
    settle(&session, cx);
    session.read_with(cx, |session, _| {
        assert!(session.services.dispatch.unsent().expect("it").is_empty());
        assert_eq!(session.given_answer(message.id), None);
    });
}

/// After a restart nothing on the card says that an answer still waits.
#[gpui::test]
fn another_answer_takes_the_place_of_one_that_waits(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle(&session, cx);
    session.read_with(cx, |session, _| {
        let (message, dispatch) = (invitation(session), &session.services.dispatch);
        let account = session.account(&message.account).expect("an account");
        for (attendance, subject) in [
            (Attendance::Accepted, "Accepted: Layout"),
            (Attendance::Declined, "Declined: Layout"),
        ] {
            let answer = MeetingAnswer {
                attendance,
                subject: subject.into(),
                text: subject.into(),
            };
            let later = Utc::now() + TimeDelta::hours(1);
            let written = dispatch.answer_meeting(account, message.id, &answer, later, None);
            written.expect("written");
        }
        let waiting = dispatch.unsent().expect("the outbox");
        let subjects: Vec<_> = waiting.iter().map(|it| &it.content.mail.subject).collect();
        assert_eq!(subjects, ["Declined: Layout"]);
    });
}
