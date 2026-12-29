//! Quiet from the preview to the mail and back.

use letter_attention::{IncidentWatch, Proven, ReturnItem, Target};

use super::*;
use crate::app::triage::{Command, Consent, Rehearsal, Role, Why};

const STARTED: &str = "Attack started on 192.0.2.14";
const STARTED_TEXT: &str = "We detected an attack on 192.0.2.14.\n\n\
     The traffic is filtered now. No action is needed on your side.";
const OVER: &str = "Attack ended on 192.0.2.14";
const OVER_TEXT: &str = "The attack on 192.0.2.14 has ended.\n\n\
     The traffic is back to normal. No action is needed on your side.";

impl Bench {
    /// Attacks of the last days, the newest first, each with its end.
    fn attacks(&self, count: i64) -> Vec<MessageId> {
        let mut ids = Vec::new();
        for number in 0..count {
            let begin = TimeDelta::hours(5 + 12 * number);
            ids.push(self.receive(HOST, STARTED, STARTED_TEXT, begin));
            let end = begin - TimeDelta::minutes(9);
            ids.push(self.receive(HOST, OVER, OVER_TEXT, end));
        }
        ids
    }
}

/// Agrees to what the preview has ticked and meant.
pub(super) fn consent(rehearsal: &Rehearsal) -> Consent {
    let Consent::Texts(party, _) = &rehearsal.consent else {
        return rehearsal.consent.clone();
    };
    let meant = rehearsal.texts.iter().filter(|text| text.is_meant);
    let texts = meant.filter_map(|text| text.proposed.as_ref());
    let texts = texts.map(|proposed| proposed.text.clone()).collect();
    Consent::Texts(party.clone(), texts)
}

#[test]
fn the_mail_goes_where_the_preview_said_and_comes_back() {
    let bench = Bench::new();
    let desk = bench.start();
    let attacks = bench.attacks(4);
    let changed = format!("{STARTED_TEXT}\nPlease confirm this within 24 hours.");
    let odd = bench.receive(HOST, STARTED, &changed, TimeDelta::hours(2));
    desk.catch_up().expect("caught up");
    assert!(attacks.iter().all(|id| bench.place(*id) != Place::Quiet));

    let rehearsal = desk.rehearser.rehearse(attacks[0]);
    let rehearsal = rehearsal.expect("a preview").expect("the mail is here");
    let meant: Vec<_> = rehearsal.texts.iter().filter(|it| it.is_meant).collect();
    let roles: Vec<_> = meant.iter().filter_map(|text| text.role).collect();
    assert!(roles.contains(&Role::Start) && roles.contains(&Role::End));
    let quiet: Vec<_> = meant
        .iter()
        .flat_map(|text| &text.mails)
        .filter(|mail| mail.why.is_none())
        .map(|mail| mail.id)
        .collect();
    assert_eq!(quiet.len(), 8, "{meant:#?}");
    assert!(!quiet.contains(&odd));

    let id = desk.decisions.agree(&consent(&rehearsal), None);
    let id = id.expect("agreed");
    desk.catch_up().expect("caught up");
    assert!(quiet.iter().all(|id| bench.place(*id) == Place::Quiet));
    assert_ne!(bench.place(odd), Place::Quiet);

    // Words the examples did not have are covered, and followed on the way back.
    let later = bench.receive(HOST, STARTED, STARTED_TEXT, TimeDelta::minutes(30));
    let new = format!("{STARTED_TEXT}\nThe weather is fine.");
    let new = bench.receive(HOST, STARTED, &new, TimeDelta::minutes(20));
    desk.catch_up().expect("caught up");
    assert_eq!(bench.place(later), Place::Quiet);
    assert_ne!(bench.place(new), Place::Quiet);
    let agreement = desk.decisions.agreement_of(later).expect("read");
    assert_eq!(agreement.map(|it| it.decision), Some(id));

    desk.decisions.undo_decision(id).expect("undone");
    desk.catch_up().expect("caught up");
    let all = quiet.iter().chain([&later]);
    assert!(all.into_iter().all(|id| bench.place(*id) != Place::Quiet));
    bench.assert_balance(&desk);
}

#[test]
fn a_trial_and_a_preview_leave_everything_in_sight() {
    let bench = Bench::new();
    let desk = bench.start();
    let attacks = bench.attacks(3);
    desk.catch_up().expect("caught up");
    let rehearsal = desk.rehearser.rehearse(attacks[0]).expect("a preview");
    let rehearsal = rehearsal.expect("the mail is here");
    let until = Utc::now() + TimeDelta::days(7);
    let agreed = desk.decisions.agree(&consent(&rehearsal), Some(until));
    agreed.expect("agreed");
    desk.catch_up().expect("caught up");
    assert!(attacks.iter().all(|id| bench.place(*id) != Place::Quiet));
    let agreement = desk.decisions.agreement_of(attacks[0]).expect("read");
    assert!(agreement.is_some_and(|it| it.trial_until.is_some()));
}

#[test]
fn a_sentence_the_user_requires_keeps_mail_without_it_in_sight() {
    let bench = Bench::new();
    let desk = bench.start();
    let short = "The nightly report of the archive is here.\n\nIt has 214 pages.";
    let long = format!("{short}\n\nThe reference is 4711.");
    let mut ids = Vec::new();
    for day in 1..=8 {
        let text = if day % 2 == 0 { short } else { &long };
        ids.push(bench.receive(HOST, "Nightly report", text, TimeDelta::days(day)));
    }
    desk.catch_up().expect("caught up");
    let rehearsal = desk.rehearser.rehearse(ids[0]).expect("a preview");
    let rehearsal = rehearsal.expect("the mail is here");
    let index = rehearsal.texts.iter().position(|text| text.is_meant);
    let index = index.expect("a text");
    let proposed = rehearsal.texts[index].proposed.clone().expect("proposed");
    let varying = proposed.sentences.iter().find(|it| !it.is_required);
    let varying = varying.expect("one that may be missing");
    assert_eq!(varying.missing_in, 4);
    let mut text = proposed.text.clone();
    text.require(varying.hash, true);
    let again = desk.rehearser.try_again(&rehearsal, index, text);
    let again = again.expect("tried");
    let refused: Vec<_> = again.mails.iter().filter_map(|mail| mail.why).collect();
    let missing = Why::Proof(Proven::HasEveryRequiredSentence);
    assert_eq!(refused, [missing; 4]);
}

/// The later word counts, and taking it back leaves the earlier one.
#[test]
fn mail_that_was_kept_visible_becomes_quiet_when_the_user_says_so() {
    let bench = Bench::new();
    let desk = bench.start();
    let attacks = bench.attacks(3);
    desk.catch_up().expect("caught up");
    let item = ReturnItem::Mail(bench.key(attacks[0]));
    let kept = desk.decisions.carry_out(item, Command::StayVisible);
    kept.expect("kept visible");
    desk.catch_up().expect("caught up");
    let rehearsal = desk.rehearser.rehearse(attacks[0]).expect("a preview");
    let rehearsal = rehearsal.expect("the mail is here");
    let until = Utc::now() + TimeDelta::days(7);
    let trial = desk.decisions.agree(&consent(&rehearsal), Some(until));
    let trial = trial.expect("on trial");
    desk.catch_up().expect("caught up");
    assert_eq!(bench.place(attacks[0]), Place::Ordinary);
    let known = desk.decisions.agreement_of(attacks[0]).expect("read");
    assert_eq!(known.map(|it| it.decision), Some(trial));
    desk.decisions.undo_decision(trial).expect("undone");
    let meant = rehearsal.texts.iter().filter(|it| it.is_meant);
    assert_eq!(meant.map(|text| text.quiet()).sum::<usize>(), 6);
    let id = desk.decisions.agree(&consent(&rehearsal), None);
    desk.catch_up().expect("caught up");
    assert_eq!(bench.place(attacks[0]), Place::Quiet);
    desk.decisions
        .undo_decision(id.expect("agreed"))
        .expect("undone");
    desk.catch_up().expect("caught up");
    assert_eq!(bench.place(attacks[0]), Place::Ordinary);
}

/// Quiet is only safe while somebody watches for the end.
#[test]
fn an_attack_that_does_not_end_comes_forward_out_of_the_quiet() {
    let bench = Bench::new();
    let desk = bench.start();
    let attacks = bench.attacks(4);
    desk.catch_up().expect("caught up");
    let rehearsal = desk.rehearser.rehearse(attacks[0]).expect("a preview");
    let consented = consent(&rehearsal.expect("the mail is here"));
    desk.decisions.agree(&consented, None).expect("agreed");
    let open = bench.receive(HOST, STARTED, STARTED_TEXT, TimeDelta::minutes(61));
    desk.catch_up().expect("caught up");
    assert_eq!(bench.place(open), Place::Quiet);

    let watch = IncidentWatch::new(bench.work.clone());
    let broken = watch.check(Utc::now()).expect("checked");
    assert_eq!(broken.len(), 1);
    desk.troubles.was_read(AccountId::from_address(ME));
    desk.finish().expect("finished");
    assert_eq!(bench.place(open), Place::NeedsMe);
}

#[test]
fn a_newsletter_is_agreed_to_by_its_name_and_by_all() {
    let bench = Bench::new();
    let desk = bench.start();
    let every = Target::every_newsletter();
    let rehearsal = desk.rehearser.rehearse_every_newsletter().expect("read");
    assert_eq!(rehearsal.consent, Consent::Newsletter(every.clone()));
    assert!(rehearsal.texts.is_empty());
    let id = desk.decisions.agree(&rehearsal.consent, None);
    let known = desk.decisions.agreement_about(every).expect("read");
    assert_eq!(known.map(|it| it.decision), id.ok());
}

/// "May concern you" was said of mail whose text nobody had seen.
#[test]
fn mail_without_its_text_is_told_apart_in_the_preview() {
    let bench = Bench::new();
    let desk = bench.start();
    let attacks = bench.attacks(3);
    let early = bench.receive_early(HOST, STARTED, TimeDelta::days(3));
    desk.catch_up().expect("caught up");

    let rehearsal = desk.rehearser.rehearse(attacks[0]).expect("a preview");
    let rehearsal = rehearsal.expect("the mail is here");
    let others: Vec<_> = rehearsal.others.iter().map(|it| (it.id, it.why)).collect();
    assert!(
        others.contains(&(early, Some(Why::NotLoaded))),
        "{others:?}"
    );
}
