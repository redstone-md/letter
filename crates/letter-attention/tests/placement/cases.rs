//! Which messages belong together, and repeated analysis (5.4, 17.1).

use letter_attention::{Act, CaseState, Place, Standing, Target};
use letter_core::Gap;

use crate::{
    mail::{HOST, Mail, hour},
    world::{FRIEND, World},
};

fn ticket(at: i64, number: &str, text: &str) -> Mail {
    Mail::new(HOST, hour(at), &format!("Complaint {number}"), text)
}

const THREAT: &str = "Please send us a statement within 24 hours or it will be locked.";

#[test]
fn a_case_number_joins_threads_and_accounts() {
    let world = World::new();
    let first = ticket(0, "NN-417", THREAT);
    let mut copy = first.clone();
    copy.account = "other@me.example";
    let reminder = ticket(6, "NN-417", "We are still waiting.");
    for mail in [&first, &copy, &reminder] {
        assert_eq!(world.deliver(mail).place, Place::NeedsMe);
    }
    assert_eq!(world.book.cases.lock().expect("cases").len(), 1);
    assert_eq!(world.case_of(&reminder).messages.len(), 3);
}

#[test]
fn another_number_in_the_same_thread_is_another_case() {
    let world = World::new();
    let first = ticket(0, "NN-500", THREAT);
    let second = ticket(1, "NN-501", THREAT).in_thread_of(&first);
    world.deliver(&first);
    world.deliver(&second);

    assert_ne!(world.case_of(&first).id, world.case_of(&second).id);
}

/// The other account may read its copy hours after the case was settled.
#[test]
fn the_same_message_in_another_account_does_not_come_back() {
    let world = World::new();
    let from = "mira@freemail.example";
    world.knows(from, Standing::Proven, FRIEND);
    let question = Mail::new(from, hour(0), "Friday", "Does Friday suit you?");
    world.deliver(&question);
    world.put(&question, CaseState::Done, hour(1));

    let mut copy = question.clone();
    copy.account = "other@me.example";
    copy.at = hour(2);

    assert_eq!(world.deliver(&copy).place, Place::Ordinary);
    assert_eq!(world.case_of(&copy).state, CaseState::Done);
}

#[test]
fn a_repeated_analysis_changes_nothing_and_never_reopens() {
    let world = World::new();
    let first = ticket(0, "NN-417", THREAT);
    let before = world.deliver(&first);
    let case = world.case_of(&first);

    let again = world.deliver(&first);
    assert_eq!(again.place, before.place);
    assert_eq!(again.alert, before.alert);
    assert_eq!(world.case_of(&first), case);

    world.put(&first, CaseState::Done, hour(3));
    assert_eq!(world.deliver(&first).place, Place::Ordinary);
    assert_eq!(world.case_of(&first).state, CaseState::Done);
}

/// Mail is read newest first at the start; the case keeps the latest date.
#[test]
fn an_older_message_does_not_replace_the_date() {
    let world = World::new();
    let newer = ticket(10, "NN-417", THREAT);
    let older = ticket(0, "NN-417", THREAT);
    world.deliver(&newer);
    world.deliver(&older);

    let due = world.case_of(&newer).content.due.and_then(|due| due.at);
    assert_eq!(due, Some(hour(34)));
}

/// Headers are read first. What they lack decides about the case.
#[test]
fn a_mail_joins_a_case_only_when_its_text_is_here() {
    let world = World::new();
    let first = ticket(0, "NN-417", THREAT);
    world.deliver(&first);

    let whole = ticket(5, "NN-417", "The ticket has been closed.");
    let mut headers = whole.clone();
    headers.content.alternatives.clear();
    headers.content.gaps.push(Gap::TextMissing);
    assert_eq!(world.deliver(&headers).place, Place::Unclear);
    assert_eq!(world.deliver(&whole).place, Place::Ordinary);
    assert_eq!(world.case_of(&first).state, CaseState::Done);
}

#[test]
fn a_mail_taken_out_of_its_case_does_not_return_to_it() {
    let world = World::new();
    let first = ticket(0, "NN-417", THREAT);
    let second = ticket(5, "NN-417", "We still wait.");
    world.deliver(&first);
    world.deliver(&second);

    world.decide(hour(6), Act::NotACase, Target::Mail(second.key()));
    assert_eq!(world.deliver(&second).place, Place::Ordinary);
    assert_eq!(world.deliver(&first).place, Place::NeedsMe);
}
