//! The preview tells the truth in the corners as well.

use letter_attention::{ReturnItem, Target};

use super::*;
use crate::{
    app::triage::{Command, Consent, Rehearsal, Why},
    attention::quiet_preview::choice::Choice,
};

const REPORT: &str = "The nightly report of the archive is here.\n\nIt has 214 pages.";
const LONG: &str = "The nightly report of the archive is here.\n\nIt has 214 pages.\n\n\
     The copy was sealed.";

fn texts(rehearsal: &Rehearsal) -> Consent {
    let Consent::Texts(party, _) = &rehearsal.consent else {
        return rehearsal.consent.clone();
    };
    let ticked = rehearsal.texts.iter().filter(|it| it.can_be_ticked());
    let ticked = ticked.filter_map(|it| Some(it.proposed.as_ref()?.text.clone()));
    Consent::Texts(party.clone(), ticked.collect())
}

fn reports(bench: &Bench, text: &str, days: impl Iterator<Item = i64>) -> Vec<MessageId> {
    days.map(|day| bench.receive(HOST, "Nightly report", text, TimeDelta::days(day)))
        .collect()
}

/// The user took quiet back with S, and changes their mind once more.
#[test]
fn a_text_that_was_made_visible_again_can_be_quiet_again() {
    let bench = Bench::new();
    let desk = bench.start();
    let ids = reports(&bench, REPORT, 1..5);
    desk.catch_up().expect("caught up");
    let look = || {
        let rehearsal = desk.rehearser.rehearse(ids[0]).expect("a preview");
        rehearsal.expect("the mail is here")
    };
    desk.decisions.agree(&texts(&look()), None).expect("agreed");
    desk.catch_up().expect("caught up");
    assert!(ids.iter().all(|id| bench.place(*id) == Place::Quiet));
    let item = ReturnItem::Mail(bench.key(ids[0]));
    let kept = desk.decisions.carry_out(item, Command::StayVisible);
    kept.expect("kept visible");
    desk.catch_up().expect("caught up");
    assert!(ids.iter().all(|id| bench.place(*id) != Place::Quiet));

    let again = look();
    let meant = again.texts.iter().filter(|text| text.is_meant);
    assert_eq!(
        meant.map(|text| text.quiet()).sum::<usize>(),
        4,
        "{again:#?}"
    );
    desk.decisions.agree(&texts(&again), None).expect("agreed");
    desk.catch_up().expect("caught up");
    assert!(ids.iter().all(|id| bench.place(*id) == Place::Quiet));
}

/// S speaks of mail like this, and the agreement knew more wordings than one.
#[test]
fn stay_visible_ends_quiet_for_every_wording_of_the_text() {
    let bench = Bench::new();
    let desk = bench.start();
    let mut ids = reports(&bench, REPORT, [1, 3, 5, 7].into_iter());
    ids.extend(reports(&bench, LONG, [2, 4, 6, 8].into_iter()));
    desk.catch_up().expect("caught up");
    let rehearsal = desk.rehearser.rehearse(ids[0]).expect("a preview");
    let consent = texts(&rehearsal.expect("the mail is here"));
    desk.decisions.agree(&consent, None).expect("agreed");
    desk.catch_up().expect("caught up");
    let is_quiet = || {
        ids.iter()
            .filter(|id| bench.place(**id) == Place::Quiet)
            .count()
    };
    assert_eq!(is_quiet(), 8);

    let item = ReturnItem::Mail(bench.key(ids[0]));
    let kept = desk.decisions.carry_out(item, Command::StayVisible);
    let kept = kept.expect("kept visible");
    desk.catch_up().expect("caught up");
    assert_eq!(is_quiet(), 0);
    let next = reports(&bench, LONG, [0].into_iter())[0];
    desk.catch_up().expect("caught up");
    assert_ne!(bench.place(next), Place::Quiet);
    desk.decisions.undo(&kept).expect("undone");
    desk.catch_up().expect("caught up");
    assert_eq!(is_quiet(), 8);
}

/// Every issue has a text of its own, so S has to speak of the newsletter.
#[test]
fn a_newsletter_that_stays_visible_does_so_with_its_next_issue() {
    let bench = Bench::new();
    let desk = bench.start();
    let issue = |number: i64| {
        let head = format!(
            "Lamps of the week {number}\r\nList-Id: <weekly.lamp-shop.example>\r\n\
             List-Unsubscribe: <https://lamp-shop.example/off>\r\nPrecedence: bulk"
        );
        let words = ["red", "green", "blue", "white", "black", "brown", "grey"];
        let color = words[usize::try_from(number).expect("small")];
        let text = format!("The {color} lamp is here. See the {color} one in the shop.");
        let from = "Lamp Shop <news@lamp-shop.example>";
        bench.receive(from, &head, &text, TimeDelta::days(number))
    };
    let ids: Vec<_> = (2..=6).map(issue).collect();
    desk.catch_up().expect("caught up");
    let all = Consent::Newsletter(Target::every_newsletter());
    desk.decisions.agree(&all, None).expect("agreed");
    desk.catch_up().expect("caught up");
    assert_eq!(bench.place(ids[0]), Place::Quiet);
    let item = ReturnItem::Mail(bench.key(ids[0]));
    let kept = desk.decisions.carry_out(item, Command::StayVisible);
    kept.expect("kept visible");
    let next = issue(1);
    desk.catch_up().expect("caught up");
    assert_ne!(bench.place(next), Place::Quiet);

    // And Q means it again, for every issue.
    let rehearsal = desk.rehearser.rehearse(ids[0]).expect("a preview");
    let rehearsal = rehearsal.expect("the mail is here");
    let one = rehearsal.consent.clone();
    desk.decisions.agree(&one, None).expect("agreed");
    desk.catch_up().expect("caught up");
    assert_eq!(bench.place(ids[0]), Place::Quiet);
    assert_eq!(bench.place(next), Place::Quiet);
}

/// A text that may lack a sentence covers mail that stands on another line. The
/// sheet has to say so, and the mail goes exactly there.
#[test]
fn the_sheet_counts_mail_that_goes_with_another_text() {
    let bench = Bench::new();
    let desk = bench.start();
    let start = "The backup of the archive has started.\n\nIt has 214 pages.";
    let ended = format!("{start}\n\nNo action is needed on your side.");
    let ids = reports(&bench, &ended, 1..=5);
    let short = reports(&bench, start, 6..=6)[0];
    desk.catch_up().expect("caught up");
    let rehearsal = desk.rehearser.rehearse(ids[0]).expect("a preview");
    let mut choice = Choice::new(rehearsal.expect("the mail is here"), Some(ids[0]));
    assert_eq!(choice.quiet(), 5);
    let is_kept = |choice: &Choice| {
        let mut kept = choice.kept.iter().flat_map(|kept| kept.mails.iter());
        kept.any(|mail| mail.id == short)
    };
    assert!(is_kept(&choice));

    let (index, sentences) = choice.sentences().expect("its sentences");
    let needless = sentences.iter().find(|it| it.words.contains("action"));
    let needless = needless.expect("the sentence").hash;
    let text = choice.require(index, needless).expect("a text");
    let tried = desk.rehearser.try_again(&choice.rehearsal, index, text);
    choice.tried(index, tried.expect("tried"));
    assert_eq!(choice.quiet(), 6);
    assert!(!is_kept(&choice));
    let consent = choice.consent();
    desk.decisions.agree(&consent, None).expect("agreed");
    desk.catch_up().expect("caught up");
    assert_eq!(bench.place(short), Place::Quiet);
}

/// Nobody is told that a person could be made quiet, nor why in wrong words.
#[test]
fn mail_from_a_person_i_write_to_cannot_be_ticked() {
    let bench = Bench::new();
    let desk = bench.start();
    let leo = "Leo Marsh <leo@people.example>";
    bench.receive(leo, "Hello", "The tent is dry again.", TimeDelta::days(9));
    let raw = format!(
        "From: {ME}\r\nTo: leo@people.example\r\nDate: {}\r\nMessage-ID: <1@me.example>\r\n\
         Subject: Your tent\r\n\r\nYour tent is still here.\r\n",
        (Utc::now() - TimeDelta::days(8)).to_rfc2822()
    );
    let sent = MimeParser.parse(raw.as_bytes(), None, ReadStage::Complete);
    let account = AccountId::from_address(ME);
    let folder = bench.store.folder_with_role(&account, FolderRole::Sent);
    let folder = folder.expect("a folder").id;
    let state = MessageState {
        uid: Some(1),
        seen: true,
        ..MessageState::default()
    };
    let sent = sent.expect("a mail");
    let stored = bench.store.insert_message(&account, folder, &sent, state);
    stored.expect("stored");
    desk.catch_up().expect("caught up");
    let next = bench.receive(leo, "Photos", "The photos are done.", TimeDelta::days(2));
    desk.catch_up().expect("caught up");
    let rehearsal = desk.rehearser.rehearse(next).expect("a preview");
    let rehearsal = rehearsal.expect("the mail is here");
    assert!(rehearsal.texts.is_empty(), "{:#?}", rehearsal.texts);
    let why: Vec<_> = rehearsal
        .others
        .iter()
        .filter_map(|mail| mail.why)
        .collect();
    // Also for the first one, which came before the user wrote to him.
    assert_eq!(why, [Why::FromPerson, Why::FromPerson]);
}
