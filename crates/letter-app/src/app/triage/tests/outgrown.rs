//! Cases of older rules go once, and only these.

use letter_attention::{
    Act, CaseChange, CaseDraft, CaseId, ClosedBy, Deadline, DeadlineBasis, DecidedBy, NewDecision,
    OrganisationId, Quote, Reason, ReasonValue, Rule, Target,
};
use letter_core::{SourceRange, TextPart};

use super::*;

const LOG: &str = "Some jobs were not successful. Build failed in 3 minutes and 12 seconds.";
const RUN: &str = "Run failed: CI - main";

fn because(rule: Rule, words: &str) -> Reason {
    Reason {
        rule,
        value: ReasonValue::Quote(words.into()),
        source: None,
    }
}

impl Bench {
    /// What an older version left behind: the mail, and a case of its own that
    /// was announced.
    pub(super) fn old_case(&self, title: &str, text: &str, ago: TimeDelta) -> (MessageId, CaseId) {
        let mail = self.store_as(true, HOST, title, text, ago);
        let draft = CaseDraft {
            title: title.into(),
            reasons: vec![because(Rule::Loss, "failed")],
            ..self.sample()
        };
        (mail, self.open(mail, draft))
    }

    fn open(&self, mail: MessageId, draft: CaseDraft) -> CaseId {
        let at = self.store.message(mail).expect("a message").sent_at;
        let change = CaseChange::Open(Box::new(draft));
        let case = self.work.apply(&self.key(mail), at, &change);
        case.expect("applied").expect("a case")
    }

    fn sample(&self) -> CaseDraft {
        CaseDraft {
            party: Party::Organisation(OrganisationId::new("host-nord.example")),
            who: "Host Nord".into(),
            title: String::new(),
            account: AccountId::from_address(ME),
            due: None,
            has_countdown: false,
            consequence: None,
            answer_way: letter_attention::AnswerWay::Unknown,
            case_number: None,
            matter: None,
            objects: Vec::new(),
            reasons: Vec::new(),
            invitation: None,
        }
    }

    /// The first start with new rules.
    fn judge_again(&self, mails: &[MessageId]) {
        let desk = self.start();
        let keys: Vec<_> = mails.iter().map(|id| self.key(*id)).collect();
        desk.repair.place_again(&keys).expect("judged");
        desk.catch_up().expect("caught up");
        self.assert_balance(&desk);
    }
}

#[test]
fn twelve_old_cases_of_one_failing_work_become_one() {
    let bench = Bench::new();
    let before = bench.alerts();
    let runs = (0..12).map(|run| {
        let title = format!("{RUN} ({:x})", 0xabc_1234 + run);
        bench.old_case(&title, LOG, TimeDelta::hours(30 - run)).0
    });
    let runs: Vec<_> = runs.collect();
    assert_eq!(bench.cases(CaseState::NeedsMe).len(), 12);

    bench.judge_again(&runs);
    let cases = bench.cases(CaseState::NeedsMe);
    assert_eq!(cases.len(), 1, "{cases:#?}");
    assert_eq!(cases[0].messages.len(), 12);
    // Eleven hours touch two days at most.
    assert!(bench.alerts() <= before + 2, "at most one a day");
}

/// The older reminders join the newest or the oldest, whichever is read first.
#[test]
fn old_cases_about_one_domain_become_one_and_others_stay() {
    for is_reversed in [false, true] {
        let bench = Bench::new();
        let old = |title: &str, domain: &str, days| {
            let text = format!("{domain} expires in 30 days. Please renew it.");
            bench.old_case(title, &text, TimeDelta::days(days)).0
        };
        let mut mails = vec![
            old("Your domain expires", "birch-lane.example", 9),
            old("Second notice", "birch-lane.example", 5),
            old("Final notice", "birch-lane.example", 2),
            old("Your domain", "fern-hill.example", 1),
        ];
        let (renamed, id) = bench.old_case(
            "Your third domain",
            "oak-hill.example expires in 30 days. Please renew it.",
            TimeDelta::days(3),
        );
        bench.work.rename(id, "Ask Mira").expect("renamed");
        mails.push(renamed);
        mails.push(old("Last call", "oak-hill.example", 4));
        if is_reversed {
            mails.reverse();
        }

        bench.judge_again(&mails);
        let mut cases = bench.cases(CaseState::NeedsMe);
        cases.sort_by_key(|case| case.messages.len());
        assert_eq!(cases.pop().expect("the domain").messages.len(), 3);
        let titles: Vec<_> = cases.iter().map(|case| &case.content.title).collect();
        assert!(titles.contains(&&"Ask Mira".to_owned()), "{titles:?}");
        assert!(titles.contains(&&"Your domain".to_owned()), "{titles:?}");
    }
}

#[test]
fn a_mail_that_names_no_loss_any_more_leaves_now() {
    let bench = Bench::new();
    let (mail, _) = bench.old_case("Your report", "Here is your report.", TimeDelta::hours(5));
    bench.judge_again(&[mail]);
    assert!(bench.cases(CaseState::NeedsMe).is_empty());
    assert_ne!(bench.place(mail), Place::NeedsMe);
}

/// He pressed a key by mistake and wants to see the case again.
#[test]
fn undo_brings_back_a_case_that_newer_rules_would_not_open() {
    let bench = Bench::new();
    let desk = bench.start();
    let commands = [
        Command::Spam,
        Command::StayVisible,
        Command::NotACase,
        Command::Done,
    ];
    for (days, command) in (100..).zip(commands) {
        let text = "Here is your report.";
        let (mail, id) = bench.old_case("Your report", text, TimeDelta::days(days));
        let receipt = desk
            .decisions
            .carry_out(ReturnItem::Case(id), command.clone());
        desk.decisions
            .undo(&receipt.expect("carried out"))
            .expect("taken back");
        let case = bench.work.case_of(&bench.key(mail)).expect("read");
        let state = case.map(|case| (case.id, case.state));
        assert_eq!(state, Some((id, CaseState::NeedsMe)), "{command:?}");
        assert_eq!(bench.place(mail), Place::NeedsMe, "{command:?}");
    }
}

/// Each of them is one the user touched, or one that still warns.
#[test]
fn every_other_case_stays() {
    let bench = Bench::new();
    let hello = "Here is your report.";
    let (renamed, id) = bench.old_case("Report 1", hello, TimeDelta::hours(1));
    bench
        .work
        .rename(id, "Look at the report")
        .expect("renamed");

    let dated = bench.store_as(true, HOST, "Report 2", hello, TimeDelta::hours(2));
    let own_date = Deadline {
        at: Some(Utc::now() + TimeDelta::days(3)),
        other_reading: None,
        basis: DeadlineBasis::SetByUser,
        is_uncertain: false,
        quote: Quote {
            text: String::new(),
            source: SourceRange {
                part: TextPart::Subject,
                start: 0,
                end: 0,
            },
        },
    };
    bench.open(
        dated,
        CaseDraft {
            title: "Report 2".into(),
            due: Some(own_date),
            ..bench.sample()
        },
    );

    let (by_hand, _) = bench.old_case("Report 3", hello, TimeDelta::hours(3));
    let decision = NewDecision {
        by: DecidedBy::You,
        act: Act::NeedsMe,
        target: Target::Mail(bench.key(by_hand)),
    };
    bench.work.decide(Utc::now(), &decision).expect("decided");

    let (first, id) = bench.old_case("Report 4", hello, TimeDelta::hours(5));
    let second = bench.store_as(true, HOST, "Report 4", hello, TimeDelta::hours(4));
    let joins = CaseChange::Update {
        case: id,
        update: Box::default(),
    };
    let at = Utc::now() - TimeDelta::hours(4);
    bench
        .work
        .apply(&bench.key(second), at, &joins)
        .expect("joined");

    let (known, _) = bench.old_case("Report 5", hello, TimeDelta::hours(6));
    let asked = CaseDraft {
        title: "Report 5".into(),
        reasons: vec![because(Rule::KnownPerson, "report")],
        ..bench.sample()
    };
    bench.open(known, asked);

    let stranger = "Fern <desk@fern-host.example>";
    let warned = "Your account will be closed.";
    let unknown = bench.store_as(true, stranger, "Notice", warned, TimeDelta::hours(7));
    let warning = CaseDraft {
        title: "Notice".into(),
        party: Party::Organisation(OrganisationId::new("fern-host.example")),
        reasons: vec![because(Rule::Loss, "account will be closed")],
        ..bench.sample()
    };
    bench.open(unknown, warning);

    let later = bench.old_case("Report 6", hello, TimeDelta::hours(8));
    let now = Utc::now();
    let set = bench
        .work
        .set_state(later.1, CaseState::Later, ClosedBy::You, now);
    set.expect("put off");

    let mails = [
        renamed, dated, by_hand, first, second, known, unknown, later.0,
    ];
    bench.judge_again(&mails);
    for mail in mails {
        let case = bench.work.case_of(&bench.key(mail)).expect("read");
        assert!(
            case.is_some(),
            "{}",
            bench.store.message(mail).expect("it").subject
        );
    }
}
