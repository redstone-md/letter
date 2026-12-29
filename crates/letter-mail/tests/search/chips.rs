//! Limits of a search.

use chrono::{Local, TimeDelta};
use letter_accounts::AccountId;
use letter_core::{Address, CalendarMethod, CalendarPart, MailKind, Place};
use letter_mail::{Chip, FolderRole, MessageState, SearchQuery, SearchedFolder, Trait};

use crate::archive::{Archive, OWNER, days_ago, mail, subjects, with_file};

#[test]
fn people_are_found_by_what_they_did() {
    let archive = Archive::new();
    archive.add(&mail("Bill", 1, "Eva wrote this"));
    let mut answer = mail("Answer", 2, "Text about Nord");
    answer.content.from = vec![Address::new("Eva Malá", OWNER)];
    answer.content.to = vec![Address::new("Нина Орлова", "nina@orlov.example")];
    archive.add_to(FolderRole::Sent, &answer, MessageState::default());

    assert_eq!(archive.subjects("from:nord"), ["Bill"]);
    assert_eq!(archive.subjects("to:\"нина орл\""), ["Answer"]);
    assert_eq!(archive.subjects("person:mala"), ["Bill", "Answer"]);
    assert_eq!(
        archive.subjects("from:eva to:nina@orlov.example"),
        ["Answer"]
    );
    // An address that is not finished, and one that is.
    assert_eq!(archive.subjects("to:nina@orlov.ex"), ["Answer"]);
    assert_eq!(archive.subjects("nina@orlov.example"), ["Answer"]);
    // The person stands in the headers and the word in the text.
    assert_eq!(archive.subjects("from:no wrote"), ["Bill"]);
    assert!(archive.subjects("from:nord about").is_empty());
    assert_eq!(archive.subjects("from:hots"), ["Bill"]);
}

#[test]
fn a_case_number_counts_as_a_whole_in_any_spelling() {
    let archive = Archive::new();
    archive.add(&mail("[HN-4711] Abuse", 1, "Text"));
    archive.add(&mail("Answer", 2, "About ticket HN4711."));
    archive.add(&mail("Other", 3, "Ticket HN-47112 and 4711 euros"));

    assert_eq!(
        archive.subjects("case:hn-4711"),
        ["[HN-4711] Abuse", "Answer"]
    );
    assert_eq!(archive.subjects("case:4711"), ["[HN-4711] Abuse", "Other"]);
    assert!(archive.find("case:471").messages.is_empty());
}

#[test]
fn days_begin_where_the_user_is() {
    let archive = Archive::new();
    for days in [1, 10, 400] {
        archive.add(&mail(&format!("Mail {days}"), days, "Text"));
    }
    let day = days_ago(10).with_timezone(&Local).date_naive();

    let since = archive.with_chips([Chip::After(day)]);
    assert_eq!(subjects(&since), ["Mail 1", "Mail 10"]);
    let earlier = archive.with_chips([Chip::Before(day)]);
    assert_eq!(subjects(&earlier), ["Mail 400"]);
    let one = [Chip::After(day), Chip::Before(day + TimeDelta::days(1))];
    assert_eq!(subjects(&archive.with_chips(one)), ["Mail 10"]);
}

#[test]
fn type_place_and_marks_come_from_the_analysis() {
    let archive = Archive::new();
    let bill = archive.add(&mail("Bill", 1, "Text"));
    let code = archive.add(&mail("Code", 2, "Text"));
    let new = archive.add(&mail("New", 3, "Text"));
    archive.analyse(
        bill,
        Place::NeedsMe,
        &[("type", "money"), ("mark", "amount")],
    );
    let both = [
        ("mark", "code"),
        ("mark", "amount"),
        ("mark", "sign_in"),
        ("type", "security"),
    ];
    archive.analyse(code, Place::Quiet, &both);

    assert_eq!(archive.subjects("type:money"), ["Bill"]);
    assert_eq!(
        archive.subjects("type:money type:security"),
        ["Bill", "Code"]
    );
    assert_eq!(archive.subjects("has:amount text"), ["Bill", "Code"]);
    assert_eq!(archive.subjects("has:amount has:code"), ["Code"]);
    assert_eq!(archive.subjects("has:sign-in"), ["Code"]);
    assert_eq!(
        archive.subjects("place:quiet place:unclear"),
        ["Code", "New"]
    );
    let reach = &archive.find("type:money").reach[0];
    assert_eq!(reach.not_analysed, 1);
    // One whose analysis broke off has no type either.
    archive.store.mark_failed(new, 3).expect("a mark");
    assert_eq!(archive.find("type:money").reach[0].not_analysed, 1);

    // The next analysis replaces what the last one found.
    archive.analyse(bill, Place::Ordinary, &[("type", "travel")]);
    assert!(archive.find("type:money").messages.is_empty());
    assert_eq!(archive.subjects("has:amount"), ["Code"]);
}

#[test]
fn state_and_folder_follow_every_change() {
    let archive = Archive::new();
    let read = MessageState {
        seen: true,
        flagged: true,
        ..MessageState::default()
    };
    let old = archive.add(&mail("Old", 90, "Text"));
    archive.add_to(FolderRole::Archive, &mail("Read", 5, "Text"), read);
    let started = SearchQuery {
        chips: vec![Chip::Is(Trait::OlderUnread)],
        started: Some(days_ago(30)),
        ..SearchQuery::default()
    };
    archive.add(&mail("Fresh", 1, "Text"));

    assert_eq!(archive.subjects("is:unread"), ["Fresh", "Old"]);
    assert_eq!(subjects(&archive.answer(&started)), ["Old"]);
    assert_eq!(archive.subjects("is:starred"), ["Read"]);
    assert_eq!(
        archive.subjects("in:archive in:inbox text"),
        ["Fresh", "Read", "Old"]
    );
    archive.store.set_seen(old, true).expect("a change");
    assert_eq!(archive.subjects("is:unread"), ["Fresh"]);
}

#[test]
fn folders_go_by_the_last_part_of_their_name() {
    let archive = Archive::new();
    let folder = |name| {
        archive
            .store
            .save_folder(&archive.account, name, name, FolderRole::Other)
            .expect("a folder")
    };
    for (uid, name) in [(1, "Work/Škola"), (2, "Preškola")] {
        let state = MessageState {
            uid: Some(uid),
            ..MessageState::default()
        };
        let (folder, mail) = (folder(name), mail(name, i64::from(uid), "Text"));
        archive
            .store
            .insert_message(&archive.account, folder, &mail, state)
            .expect("a message");
    }

    assert_eq!(archive.subjects("in:škola"), ["Work/Škola"]);
    assert_eq!(archive.subjects("in:work/škola"), ["Work/Škola"]);
    assert_eq!(archive.subjects("in:skola"), ["Work/Škola"]);
    assert!(archive.find("in:nowhere").messages.is_empty());
}

#[test]
fn answered_mail_drafts_and_invitations_are_told_apart() {
    let archive = Archive::new();
    let question = mail("Question", 5, "Text");
    let mut answer = mail("Re: Question", 4, "Text");
    answer.content.from = vec![Address::new("Eva", OWNER)];
    answer.content.in_reply_to = question.content.message_id.clone();
    let mut later = mail("Once more", 3, "Text");
    later.content.in_reply_to = question.content.message_id.clone();
    let mut meeting = mail("Meeting", 2, "Text");
    meeting.content.calendar = vec![CalendarPart {
        method: CalendarMethod::Request,
        uid: "one".into(),
        sequence: 0,
        title: "Meeting".into(),
        location: String::new(),
        organiser: None,
        attendees: Vec::new(),
        starts: None,
        ends: None,
        recurrence: String::new(),
    }];
    archive.add(&question);
    for role in [FolderRole::Drafts, FolderRole::Trash] {
        archive.add_to(role, &answer, MessageState::default());
    }
    // An answer that was only begun is none.
    assert!(archive.find("is:answered").messages.is_empty());
    archive.add_to(FolderRole::Sent, &answer, MessageState::default());
    archive.add(&later);
    archive.add(&meeting);
    archive.add_to(
        FolderRole::Drafts,
        &mail("Idea", 1, ""),
        MessageState::default(),
    );

    assert_eq!(archive.subjects("is:answered"), ["Question"]);
    assert_eq!(archive.subjects("is:draft"), ["Idea", "Re: Question"]);
    assert_eq!(archive.subjects("has:invitation"), ["Meeting"]);
}

#[test]
fn an_empty_answer_names_the_chip_that_removes_most() {
    let archive = Archive::new();
    for days in 1..=4 {
        let bill = mail(&format!("Bill {days}"), days, "Text");
        let id = archive.add(&with_file(bill, "bill.pdf", "application/pdf"));
        archive.analyse(id, Place::Ordinary, &[("type", "money")]);
    }
    archive.add_to(
        FolderRole::Inbox,
        &mail("Bill to see", 9, "Text"),
        MessageState {
            flagged: true,
            ..MessageState::default()
        },
    );
    let other = AccountId::from_address("other@example.com");

    let results = archive.find("bill has:file is:starred");
    let obstacle = results.obstacle.expect("an obstacle");
    assert_eq!(obstacle.chip, Chip::Is(Trait::Starred));
    assert_eq!(obstacle.found_without, 4);

    let nowhere = archive.with_chips([
        Chip::Account(other.clone()),
        Chip::In(SearchedFolder::Role(FolderRole::Inbox)),
        Chip::Type(MailKind::Money),
    ]);
    assert_eq!(
        nowhere.obstacle.map(|it| it.chip),
        Some(Chip::Account(other))
    );
    assert_eq!(archive.find("unheard").obstacle, None);
}
