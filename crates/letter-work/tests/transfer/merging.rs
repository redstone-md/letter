//! An import into a computer that has been in use.

use std::io;

use letter_accounts::Account;
use letter_attention::{
    Act, Case, CaseState, ClosedBy, DecidedBy, Ledger, NewDecision, NewReturn, ReturnItem, Returns,
    Target,
};
use letter_core::{Address, MessageContent, StorageError};
use letter_mail::{Correspondence, People};
use letter_settings::{SavedReply, Settings};
use letter_work::{Access, AddedWork, ImportChoices, TransferError};

use crate::{
    computer::{ALL, Computer},
    mail::{day, hour, key, open, ticket},
};

impl Computer {
    fn case(&self, number: u32) -> Case {
        let case = self.work.case_of(&key(number)).expect("read");
        case.expect("a case")
    }

    fn open_case(&self, number: u32) -> Case {
        let mut draft = ticket();
        draft.case_number = Some(format!("AB-{number}"));
        let at = hour(number.into());
        self.work
            .apply(&key(number), at, &open(draft))
            .expect("a case");
        self.case(number)
    }

    fn decide(&self, at: i64, act: Act, target: Target) {
        let decision = NewDecision {
            by: DecidedBy::You,
            act,
            target,
        };
        self.work.decide(hour(at), &decision).expect("decided");
    }

    fn latest(&self, target: &Target) -> Option<Act> {
        let latest = self.work.decision(target).expect("read");
        latest.map(|decision| decision.content.act)
    }
}

fn mail(number: u32) -> Target {
    Target::Mail(key(number))
}

#[test]
fn what_names_a_case_finds_it_under_its_new_number() {
    let there = Computer::new();
    let case = there.open_case(1);
    there.decide(5, Act::Later, Target::Case(case.id));
    let away = NewReturn {
        item: ReturnItem::Case(case.id),
        due: day(4),
        time_zone: "Europe/Prague".parse().expect("a zone"),
        until_answer: false,
        note: String::new(),
    };
    there
        .work
        .set_state(case.id, CaseState::Later, ClosedBy::You, hour(5))
        .expect("later");
    there.work.put_away(hour(5), &away).expect("put away");
    // A decision about a case that is gone meanwhile.
    let gone = there.open_case(2);
    there.decide(6, Act::Done, Target::Case(gone.id));
    there.work.detach(&key(2)).expect("gone");
    there.export(&Settings::default());

    let here = Computer::new();
    for number in 11..14 {
        here.open_case(number);
    }
    let added = here.import(&there, ALL).work;

    assert_eq!((added.cases, added.decisions), (1, 2));
    let moved = here.case(1);
    assert_ne!(moved.id, case.id);
    assert_eq!(moved.state, CaseState::Later);
    let waiting = Returns::of(&here.work, &ReturnItem::Case(moved.id)).expect("read");
    assert_eq!(waiting.map(|wait| wait.content.due), Some(day(4)));
    assert_eq!(here.latest(&Target::Case(moved.id)), Some(Act::Later));
    for number in 11..15 {
        let case = here.open_case(number);
        assert_eq!(
            here.latest(&Target::Case(case.id)),
            None,
            "not its decision"
        );
    }
    assert_eq!(here.import(&there, ALL).work, AddedWork::default());
}

#[test]
fn the_later_word_of_the_user_counts() {
    let there = Computer::new();
    let here = Computer::new();
    for number in 1..4 {
        there.open_case(number);
        here.open_case(100 + number);
        here.open_case(number);
    }
    let close = |computer: &Computer, number, at| {
        let id = computer.case(number).id;
        let state = CaseState::Done;
        computer
            .work
            .set_state(id, state, ClosedBy::You, hour(at))
            .expect("closed");
    };
    // Closed over there; mail came here after that; decided here last.
    close(&there, 1, 10);
    close(&there, 2, 10);
    let more = letter_attention::CaseUpdate::default();
    let more = crate::mail::update(here.case(2).id, more);
    here.work
        .apply(&key(50), hour(20), &more)
        .expect("more mail");
    there.decide(3, Act::Done, mail(3));
    here.decide(9, Act::NeedsMe, mail(3));
    there.decide(30, Act::Pin, mail(4));
    here.decide(8, Act::Spam, mail(4));
    there.export(&Settings::default());

    let added = here.import(&there, ALL).work;

    assert_eq!((added.cases, added.continued_cases), (0, 1));
    assert_eq!(here.case(1).state, CaseState::Done);
    assert_eq!(here.case(2).state, CaseState::NeedsMe);
    assert_eq!(here.latest(&mail(3)), Some(Act::NeedsMe));
    assert_eq!(here.latest(&mail(4)), Some(Act::Pin));
    let journal = here.work.journal(10).expect("read");
    let at: Vec<_> = journal.iter().map(|line| line.at).collect();
    assert_eq!(at, [hour(30), hour(9), hour(8), hour(3)]);
}

#[test]
fn people_who_were_joined_on_either_side_stay_joined() {
    let meet = |computer: &Computer, names: &[&str]| {
        let me = key(1);
        for name in names {
            let content = MessageContent {
                to: vec![Address::new(*name, format!("{name}@example.net"))],
                ..MessageContent::default()
            };
            let letter = Correspondence {
                account: me.account(),
                content: &content,
                is_outgoing: true,
                at: hour(1),
            };
            computer.work.learn(&letter).expect("learnt");
        }
        let person = |name| {
            let person = computer.work.person_of(&format!("{name}@example.net"));
            person.expect("read").expect("known").id
        };
        computer
            .work
            .merge(person(names[0]), person(names[1]))
            .expect("joined");
    };
    let (here, there) = (Computer::new(), Computer::new());
    meet(&here, &["ann", "bob"]);
    meet(&there, &["bob", "ann"]);
    meet(&there, &["cid", "bob"]);
    there.export(&Settings::default());

    assert_eq!(here.import(&there, ALL).work.addresses, 1);

    let person = here.work.person_of("cid@example.net").expect("read");
    assert_eq!(person.expect("known").addresses.len(), 3);
}

#[test]
fn accounts_here_keep_their_servers_and_access_needs_consent() {
    let (here, there) = (Computer::new(), Computer::new());
    let edited = |computer: &Computer, change: fn(&mut Account)| {
        let id = computer.add_account("ops@example.com").id;
        computer.accounts.update(&id, change).expect("saved");
    };
    edited(&here, |account| {
        account.imap.host = "own.example.com".into()
    });
    edited(&there, |account| account.signature = "Ann".into());
    there.add_account("new@example.net");
    let mut settings = Settings {
        mcp_server: true,
        ..Settings::default()
    };
    settings.programs.let_read("ops@example.com", true);
    settings.modules.enabled.insert("ai".into());
    there.export(&settings);

    let preview = here.preview(&there);
    let account = Access::Account("ops@example.com".into());
    assert_eq!(
        preview.access,
        [Access::Server, account, Access::Module("ai".into())]
    );
    assert_eq!(preview.known_accounts, [key(1).account().clone()]);
    let imported = here.import(&there, ALL);
    assert_eq!(imported.settings, None);
    assert_eq!(imported.new_accounts.len(), 1);
    let known = &here.accounts.list().expect("accounts")[0];
    assert_eq!(known.imap.host, "own.example.com");
    assert_eq!(known.signature, "Ann");

    let access = ImportChoices {
        settings: false,
        access: true,
    };
    let imported = here.import(&there, access).settings.expect("settings");
    assert!(imported.mcp_server && imported.programs.may_read("ops@example.com"));
}

#[test]
fn a_step_that_fails_takes_everything_back() {
    let (here, there) = (Computer::new(), Computer::new());
    there.open_case(1);
    there.add_account("ops@example.com");
    let reply = SavedReply {
        name: "Offer".into(),
        ..SavedReply::default()
    };
    there.replies.add(reply).expect("a reply");
    let mut settings = Settings::default();
    settings.updates.daily = Some(true);
    settings.appearance.narrow_sidebar = true;
    there.export(&settings);
    let before = here.state();

    let import = here.open(&there).expect("a file");
    let path = here.paths.settings_file();
    let refuse = |_: &Settings| {
        Err(StorageError::Io {
            path: path.clone(),
            source: io::ErrorKind::StorageFull.into(),
        })
    };
    let result = import.apply(&here.transfer(), &here.settings(), ALL, refuse);

    assert!(matches!(&result, Err(error @ TransferError::Storage(_)) if error.is_disk_full()));
    assert_eq!(here.state(), before);
    assert!(here.accounts.list().expect("read").is_empty());
}
