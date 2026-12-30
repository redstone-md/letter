//! A computer that was used for a while.

use letter_attention::{
    Act, AlertBook, Approvals, ApprovedText, CaseState, ClosedBy, DecidedBy, Figure, History,
    KeptCopies, KeptCopy, Ledger, NewApproval, NewDecision, NewReturn, OrganisationId, ReturnItem,
    Returns, Target, TextKey,
};
use letter_core::{Address, MessageContent};
use letter_mail::{
    Correspondence, JobLog, JobOrigin, MailChange, NewJob, People, SearchQuery, UnsubscribeLog,
    UnsubscribeResult,
};
use letter_settings::SavedReply;

use crate::{
    computer::Computer,
    mail::{alert, day, host, hour, key, open, print, seen, ticket, web1},
    writing::wish,
};

fn approved() -> ApprovedText {
    ApprovedText {
        label: "Backup report".into(),
        subject_mask: "Backup #".into(),
        sender_names: vec!["host nord".into()],
        keys: vec![TextKey("backup".into())],
        parts: Vec::new(),
        file_types: Vec::new(),
        state: None,
        ended_by: Vec::new(),
    }
}

/// One of everything that the store keeps.
pub fn lived_in() -> Computer {
    let computer = Computer::new();
    let work = &computer.work;
    let mut account = computer.add_account("ops@example.com");
    account.signature = "Ann\nHost Süd".into();
    computer.accounts.save(account).expect("saved");

    let mut mail = seen(1, hour(1));
    mail.prints = vec![print("backup")];
    mail.figures = [212, -4].map(|value| Figure { place: 7, value }).into();
    work.record(&mail).expect("seen");
    work.set_read_back_to(key(1).account(), day(-90))
        .expect("read back");
    let first = work
        .apply(&key(1), hour(1), &open(ticket()))
        .expect("a case");
    let first = first.expect("a case");
    let second = work
        .apply(&key(2), hour(2), &open(ticket()))
        .expect("a case");
    let second = second.expect("a case");
    Ledger::rename(work, first, "Copyright, first").expect("renamed");
    work.set_state(second, CaseState::Later, ClosedBy::You, hour(3))
        .expect("later");
    let wait = NewReturn {
        item: ReturnItem::Case(second),
        due: day(3),
        time_zone: "Europe/Prague".parse().expect("a zone"),
        until_answer: true,
        note: "ask again".into(),
    };
    work.put_away(hour(3), &wait).expect("put away");
    let later = NewDecision {
        by: DecidedBy::You,
        act: Act::Later,
        target: Target::Case(second),
    };
    let decision = work.decide(hour(3), &later).expect("decided");
    let quiet = NewApproval {
        by: DecidedBy::You,
        act: Act::Quiet,
        party: host(),
        texts: vec![approved()],
        trial_until: None,
    };
    work.approve(hour(4), &quiet).expect("approved");
    work.save_own_object(&web1()).expect("an object");
    work.join_domain(&OrganisationId::new("host.example"), "host.example.org")
        .expect("joined");
    let mut request = alert(1, "ticket");
    request.case = Some(first);
    let shown = work.request(hour(1), &request).expect("an alert");
    work.posted(shown, hour(1)).expect("posted");
    let source = b"Subject: Copyright\r\n\r\nPlease answer.".to_vec();
    let kept = KeptCopy {
        key: key(1),
        source,
        is_complete: true,
        server_deletes_at: Some(day(20)),
    };
    work.keep(&kept).expect("kept");
    learn_people(&computer);
    keep_words(&computer);
    let moved = NewJob {
        origin: JobOrigin::You,
        change: MailChange::Seen(true),
        reason: format!("decided {}", decision.0),
        undo_of: None,
        is_urgent: false,
        hold_until: None,
        steps: Vec::new(),
    };
    JobLog::add(work, hour(3), &moved).expect("a job");
    computer
}

/// Two searches in an order of their own, a saved reply, and a newsletter that
/// was left.
fn keep_words(computer: &Computer) {
    let work = &computer.work;
    let search = |word: &str| SearchQuery {
        words: vec![word.into()],
        ..SearchQuery::default()
    };
    let bills = work.add_view("Bills", &search("invoice")).expect("a view");
    let talks = work.add_view("Talks", &search("talk")).expect("a view");
    work.order_views(&[talks, bills]).expect("an order");
    let reply = SavedReply {
        name: "Offer".into(),
        text: "Dear {name}".into(),
        files: vec!["/home/ann/price list.pdf".into()],
        ..SavedReply::default()
    };
    computer.replies.add(reply).expect("a reply");
    let left = work.wish(hour(2), &wish("list:<news>")).expect("a wish");
    work.end(left, hour(3), &UnsubscribeResult::Requested)
        .expect("left");
    work.wrote_again(left, day(15)).expect("a mail");
}

fn learn_people(computer: &Computer) {
    let work = &computer.work;
    let me = key(1);
    for (name, email) in [
        ("Bob Hill", "bob@example.net"),
        ("B. Hill", "hill@example.org"),
    ] {
        let content = MessageContent {
            to: vec![Address::new(name, email)],
            ..MessageContent::default()
        };
        let letter = Correspondence {
            account: me.account(),
            content: &content,
            is_outgoing: true,
            at: hour(5),
        };
        work.learn(&letter).expect("learnt");
    }
    let id = |email| work.person_of(email).expect("read").expect("known").id;
    work.merge(id("bob@example.net"), id("hill@example.org"))
        .expect("merged");
    People::rename(work, id("bob@example.net"), "Bobby").expect("renamed");
}
