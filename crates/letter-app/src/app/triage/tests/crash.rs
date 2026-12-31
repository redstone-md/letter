//! The program may end between any two writes (17.1).

use letter_attention::{Act, DecidedBy, KeptCopies, NewDecision, PortError, Target};
use letter_mail::{AnalysisRecord, Intake, Origin, PendingMessage, Placer};

use super::*;

/// The last write that still happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LastWrite {
    /// The message is in the mail store.
    Message,
    /// History, case and kept copy are written, the place is not.
    Case,
    /// The place is written, the alert is not.
    Place,
    /// The alert is written, and nobody noted that it is.
    Alert,
}

/// Goes the way of a message and stops there, like a program that was killed.
struct Killed {
    intake: Arc<dyn Intake>,
    after: LastWrite,
}

fn killed<T>() -> Result<T, PortError> {
    Err(PortError::unavailable("the program was killed"))
}

impl Intake for Killed {
    fn rule_version(&self) -> u32 {
        self.intake.rule_version()
    }

    fn pending(
        &self,
        message: &PendingMessage,
        origin: Origin,
    ) -> Result<AnalysisRecord, PortError> {
        let record = self.intake.pending(message, origin)?;
        if self.after == LastWrite::Case {
            return killed();
        }
        Ok(record)
    }

    fn placed(
        &self,
        message: &PendingMessage,
        record: &AnalysisRecord,
        origin: Origin,
    ) -> Result<(), PortError> {
        if self.after == LastWrite::Alert {
            self.intake.placed(message, record, origin)?;
        }
        killed()
    }
}

#[test]
fn a_crash_between_two_writes_loses_and_doubles_nothing() {
    let writes = [
        LastWrite::Message,
        LastWrite::Case,
        LastWrite::Place,
        LastWrite::Alert,
    ];
    for after in writes {
        let bench = Bench::new();
        let before = bench.alerts();
        let ticket = bench.receive(HOST, "Ticket 417", TICKET, TimeDelta::minutes(5));
        if after != LastWrite::Message {
            let intake = bench.start().intake();
            let placer = Placer::new(bench.store.clone(), Arc::new(Killed { intake, after }));
            // The error is swallowed there, as nobody reads it after a crash.
            placer.place(ticket, Origin::New).expect("a place");
        }

        // Started twice, because the first start may be killed too.
        for _ in 0..2 {
            let desk = bench.start();
            desk.catch_up().expect("caught up");
            bench.assert_balance(&desk);
        }

        let cases = bench.cases(CaseState::NeedsMe);
        assert_eq!(cases.len(), 1, "{after:?}");
        assert!(is_from_host(&cases[0]));
        assert_eq!(cases[0].messages, [bench.key(ticket)]);
        assert_eq!(bench.place(ticket), Place::NeedsMe, "{after:?}");
        assert_eq!(bench.alerts(), before + 1, "{after:?}");
        let copy = KeptCopies::has(bench.work.as_ref(), &bench.key(ticket));
        assert!(copy.expect("read"), "{after:?}");
        let alerts = bench.work.of_case(cases[0].id).expect("alerts");
        assert_eq!(alerts[0].count, 1, "{after:?}");
    }
}

/// A case of older rules is taken out and its mail joins another one.
#[test]
fn a_crash_while_an_old_case_goes_loses_no_failure() {
    let writes = [LastWrite::Case, LastWrite::Place, LastWrite::Alert];
    for after in writes {
        let bench = Bench::new();
        let runs = [(3, "abc1234"), (2, "abc1235")].map(|(hours, commit)| {
            let title = format!("Run failed: CI - main ({commit})");
            let text = "The build failed in 3 minutes.";
            bench.old_case(&title, text, TimeDelta::hours(hours)).0
        });
        let intake = bench.start().intake();
        let placer = Placer::new(bench.store.clone(), Arc::new(Killed { intake, after }));
        placer.place(runs[0], Origin::Again).expect("a place");

        for _ in 0..2 {
            let desk = bench.start();
            desk.catch_up().expect("caught up");
            bench.assert_balance(&desk);
        }
        let cases = bench.cases(CaseState::NeedsMe);
        assert_eq!(cases.len(), 1, "{after:?}");
        assert_eq!(cases[0].messages.len(), 2, "{after:?}");
    }
}

#[test]
fn a_place_that_lost_its_case_is_found_and_judged_again() {
    let bench = Bench::new();
    let desk = bench.start();
    let ticket = bench.receive(HOST, "Ticket 417", TICKET, TimeDelta::minutes(5));
    desk.catch_up().expect("caught up");

    // `work.db` went back to a copy from before the case.
    bench.work.detach(&bench.key(ticket)).expect("detached");
    assert!(bench.cases(CaseState::NeedsMe).is_empty());

    bench.assert_balance(&desk);
    assert_eq!(bench.cases(CaseState::NeedsMe).len(), 1);
}

/// Reading a mailbox back must not ring for every old mail (17.1).
#[test]
fn old_mail_calls_only_for_a_case_that_is_still_open() {
    let bench = Bench::new();
    let desk = bench.start();
    let before = bench.alerts();
    for days in 100..110 {
        let from = format!("Shop <shop{days}@new-shop.example>");
        let text = "Our prices have changed.";
        bench.store_as(false, &from, "Prices", text, TimeDelta::days(days));
    }
    desk.catch_up().expect("caught up");
    assert_eq!(bench.alerts(), before);

    bench.store_as(false, HOST, "Ticket 417", TICKET, TimeDelta::hours(3));
    desk.catch_up().expect("caught up");
    desk.catch_up().expect("caught up");
    assert_eq!(bench.alerts(), before + 1);
}

#[test]
fn a_decision_that_was_only_written_down_is_followed_at_the_next_start() {
    let bench = Bench::new();
    let from = "Eva Novak <eva@new-person.example>";
    let hello = bench.receive(from, "Hello", "I liked your talk.", TimeDelta::hours(2));
    bench.start().catch_up().expect("caught up");
    assert_eq!(bench.place(hello), Place::Unclear);
    let before = Utc::now();
    let decision = NewDecision {
        by: DecidedBy::You,
        act: Act::Spam,
        target: Target::Sender("eva@new-person.example".into()),
    };
    bench.work.decide(before, &decision).expect("written down");

    let desk = bench.start();
    let since = before - TimeDelta::minutes(1);
    desk.decisions.follow_since(since).expect("followed");
    desk.repair.settle().expect("settled");

    assert_eq!(bench.place(hello), Place::Spam);
}
