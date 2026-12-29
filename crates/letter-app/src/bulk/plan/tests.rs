use std::collections::HashSet;

use letter_accounts::AccountId;
use letter_core::{Address, MailKind, Place};
use letter_mail::{FolderRole, MailChange, MailOutline, MailOutlines, MessageId};

use super::{Group, Guard, Plan, PlanLine, Sort, Sorter, sorter::Known};
use crate::{app::triage::Command, bulk::act::BulkAct};

fn mail(number: i64, sender: usize, kind: MailKind, place: Place) -> MailOutline {
    MailOutline {
        id: MessageId(number),
        account: AccountId::from_address(["a@example.com", "b@example.com"][number as usize % 2]),
        role: FolderRole::Inbox,
        place,
        kind: Some(kind),
        seen: false,
        flagged: false,
        is_outgoing: false,
        sender,
    }
}

fn outlines() -> MailOutlines {
    let mut messages = vec![
        mail(9, 0, MailKind::Newsletter, Place::Quiet),
        mail(8, 0, MailKind::Newsletter, Place::Quiet),
        mail(7, 1, MailKind::Infrastructure, Place::NeedsMe),
        mail(6, 1, MailKind::Infrastructure, Place::Ordinary),
        mail(5, 1, MailKind::Infrastructure, Place::Ordinary),
        mail(4, 2, MailKind::Person, Place::Ordinary),
        mail(3, 3, MailKind::Person, Place::Ordinary),
        mail(2, 3, MailKind::Person, Place::Unclear),
        mail(1, 0, MailKind::Newsletter, Place::Quiet),
    ];
    messages[1].flagged = true;
    messages[8].seen = true;
    let senders = [
        ("Deals", "news@shop.example"),
        ("Host Nord", "noc@mail.host.example"),
        ("Eva", "eva@example.net"),
        ("Stranger", "x@example.org"),
    ];
    MailOutlines {
        messages,
        senders: senders
            .map(|(name, email)| Address::new(name, email))
            .to_vec(),
    }
}

fn plan(change: MailChange) -> Plan {
    let act = BulkAct::Change {
        change,
        folder: None,
    };
    let known = Known {
        written_to: HashSet::from(["eva@example.net".to_owned()]),
        important: HashSet::from(["host.example".to_owned()]),
        decided: HashSet::from([MessageId(5)]),
        unread: HashSet::new(),
    };
    let outlines = outlines();
    let sorter = Sorter {
        act: &act,
        outlines: &outlines,
    };
    let (already, lines) = sorter.sort(&known);
    Plan {
        act,
        already,
        gone: 0,
        lines,
    }
}

#[test]
fn what_may_wait_for_the_user_is_left_out_until_they_take_it_in() {
    let mut plan = plan(MailChange::Seen(true));
    let lines: Vec<_> = plan
        .lines
        .iter()
        .map(|line| {
            (
                line.sort,
                line.ids.iter().map(|id| id.0).collect::<Vec<_>>(),
            )
        })
        .collect();
    assert_eq!(
        lines,
        [
            (Sort::Takes(Group::Bulk), vec![9]),
            (Sort::Takes(Group::Notices), vec![5]),
            (Sort::Takes(Group::People), vec![3]),
            (Sort::Leaves(Guard::Case), vec![7]),
            (Sort::Leaves(Guard::Unclear), vec![2]),
            (Sort::Leaves(Guard::Starred), vec![8]),
            (Sort::Leaves(Guard::Known), vec![4]),
            (Sort::Leaves(Guard::Undecided), vec![6]),
        ]
    );
    assert_eq!((plan.count(), plan.kept(), plan.already), (3, 5, 1));
    // Every mail is in one of the numbers.
    assert_eq!(plan.count() + plan.kept() + plan.already, 9);

    plan.toggle(3);
    plan.toggle(0);
    let chosen: Vec<_> = plan.chosen().iter().map(|id| id.0).collect();
    assert_eq!(chosen, [7, 5, 3], "newest first, as in the list");
    let accounts = plan.accounts();
    assert_eq!(accounts, [(AccountId::from_address("b@example.com"), 3)]);
}

#[test]
fn what_hides_nothing_needs_no_guard_and_the_trash_keeps_what_is_open() {
    let unread = plan(MailChange::Seen(false));
    assert_eq!((unread.count(), unread.already), (1, 8));
    let starred = plan(MailChange::Flagged(true));
    assert_eq!(
        (starred.count(), starred.kept(), starred.already),
        (8, 0, 1)
    );

    let mut thrown = outlines();
    for mail in &mut thrown.messages {
        mail.role = FolderRole::Trash;
    }
    let act = BulkAct::Change {
        change: MailChange::Delete,
        folder: None,
    };
    let sorter = Sorter {
        act: &act,
        outlines: &thrown,
    };
    let (_, lines) = sorter.sort(&Known::default());
    let kept = lines.iter().filter(|line| line.is_guarded());
    let kept: Vec<_> = kept.map(|line| (line.sort, line.ids[0].0)).collect();
    assert_eq!(
        kept,
        [
            (Sort::Leaves(Guard::Case), 7),
            (Sort::Leaves(Guard::Unclear), 2),
            (Sort::Leaves(Guard::Starred), 8),
        ]
    );
}

#[test]
fn a_case_among_other_mail_is_settled_only_when_it_is_taken_in() {
    let act = BulkAct::Decide(Command::Done);
    let counts = |outlines: &MailOutlines| {
        let sorter = Sorter {
            act: &act,
            outlines,
        };
        let (_, lines) = sorter.sort(&Known::default());
        let (kept, taken): (Vec<_>, Vec<_>) = lines.iter().partition(|line| line.is_guarded());
        let sum = |lines: Vec<&PlanLine>| lines.iter().map(|line| line.count()).sum::<u64>();
        (sum(kept), sum(taken))
    };
    let mut outlines = outlines();
    assert_eq!(counts(&outlines), (1, 8));
    outlines
        .messages
        .retain(|mail| mail.place == Place::NeedsMe);
    assert_eq!(counts(&outlines), (0, 1), "nothing else was picked");
}

/// Nobody knows yet what stands in it, so no large step may hide it.
#[test]
fn mail_whose_text_is_missing_stands_on_lines_of_its_own() {
    let act = BulkAct::Change {
        change: MailChange::Seen(true),
        folder: None,
    };
    let mut outlines = outlines();
    for index in [0, 5] {
        outlines.messages[index].place = Place::Unclear;
    }
    let known = Known {
        unread: HashSet::from([9, 4].map(MessageId)),
        ..Known::default()
    };
    let sorter = Sorter {
        act: &act,
        outlines: &outlines,
    };
    let (_, lines) = sorter.sort(&known);
    let of = |guard| {
        let line = lines.iter().find(|line| line.sort == Sort::Leaves(guard));
        line.map(|line| line.ids.iter().map(|id| id.0).collect::<Vec<_>>())
    };
    assert_eq!(of(Guard::UnreadBulk), Some(vec![9]));
    assert_eq!(of(Guard::Unread), Some(vec![4]));
    assert_eq!(of(Guard::Unclear), Some(vec![2]));
}

/// The sheet may stand open while mail is read, judged and starred.
#[test]
fn a_yes_leaves_out_what_got_a_guard_while_the_plan_was_open() {
    let mut asked = plan(MailChange::Seen(true));
    // The user takes the open case in, and nothing else that is guarded.
    asked.toggle(3);
    let mut now = plan(MailChange::Seen(true));
    let (unchanged, none) = asked.chosen_still(&now);
    assert_eq!((unchanged, none), (asked.chosen(), 0));

    let taken = now.lines.iter().position(|line| line.ids == [MessageId(5)]);
    now.lines.remove(taken.expect("the line of the notice"));
    let unclear = |line: &&mut PlanLine| line.sort == Sort::Leaves(Guard::Unclear);
    let line = now.lines.iter_mut().find(unclear).expect("a line");
    line.ids.push(MessageId(5));
    let (chosen, kept) = asked.chosen_still(&now);
    let chosen: Vec<_> = chosen.iter().map(|id| id.0).collect();
    assert_eq!((chosen, kept), (vec![9, 7, 3], 1));
}
