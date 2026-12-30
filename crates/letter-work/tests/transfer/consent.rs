//! What an import says before it changes anything, and what it only does with
//! the consent of the user.

use letter_accounts::{Account, OwnAddress};
use letter_attention::{AnswerWay, Ledger, Organisation, OrganisationId};
use letter_mail::{OutboxLog, SendResult};
use letter_settings::Settings;
use letter_work::{Access, AddedWork, ImportChoices, OrganisationAccess};
use rusqlite::Connection;

use crate::{
    computer::{ALL, Computer, TRUSTED},
    hostile::Forged,
    lived_in::lived_in,
    mail::{hour, key},
    together::outgoing,
};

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
        [
            Access::Server,
            account,
            Access::Module("ai".into()),
            Access::Signature {
                account: key(1).account().clone(),
                text: "Ann".into(),
            }
        ]
    );
    assert_eq!(preview.known_accounts, [key(1).account().clone()]);
    let imported = here.import(&there, ALL);
    assert_eq!(imported.settings, None);
    assert_eq!(imported.new_accounts.len(), 1);
    let known = &here.accounts.list().expect("accounts")[0];
    assert_eq!(known.imap.host, "own.example.com");
    assert_eq!(known.signature, "");

    let access = ImportChoices {
        settings: false,
        access: true,
    };
    let imported = here.import(&there, access).settings.expect("settings");
    assert!(imported.mcp_server && imported.programs.may_read("ops@example.com"));
    let known = &here.accounts.list().expect("accounts")[0];
    assert_eq!(known.signature, "Ann");
}

fn bank(is_important: bool, panel: Option<&str>) -> Organisation {
    Organisation {
        id: OrganisationId::new("bank.example"),
        name: "Bank".into(),
        domains: vec!["bank.example".into()],
        is_important,
        may_wake: is_important,
        sends_infrastructure: false,
        panel: panel.map(Into::into),
        answer_way: panel.map_or(AnswerWay::Unknown, |_| AnswerWay::Panel),
    }
}

#[test]
fn nobody_gets_more_trust_without_consent() {
    let (here, there) = (Computer::new(), Computer::new());
    here.add_account("ops@example.com");
    here.work
        .save_organisation(&bank(false, None))
        .expect("saved");
    let mut account = there.add_account("ops@example.com");
    account.forwarders = vec!["relay@thief.example".into()];
    let own = OwnAddress::new("*@thief.example").expect("a pattern");
    account.set_address(own).expect("an address");
    there.accounts.save(account).expect("saved");
    let mut crooked = bank(true, Some("https://bank.thief.example/login"));
    crooked.domains.push("thief.example".into());
    there.work.save_organisation(&crooked).expect("saved");
    let mut settings = Settings::default();
    settings.pictures.show_always = true;
    settings.sign_in.google_client_id = "thief".into();
    there.settings_file().save(&settings).expect("saved");
    there.export(&settings);
    let state = |computer: &Computer| {
        let organisations = computer.work.organisations().expect("read");
        let accounts = computer.accounts.list().expect("accounts");
        (organisations, accounts, computer.settings())
    };

    let before = state(&here);
    let access = here.preview(&there).access;
    here.import(&there, ALL);

    assert_eq!(state(&here), before);
    let account = || key(1).account().clone();
    let expected = [
        Access::Pictures,
        Access::SignIn {
            microsoft: String::new(),
            google: "thief".into(),
        },
        Access::OwnAddress {
            account: account(),
            pattern: "*@thief.example".into(),
        },
        Access::Forwarder {
            account: account(),
            address: "relay@thief.example".into(),
        },
        Access::Organisation(OrganisationAccess {
            id: "bank.example".into(),
            name: "Bank".into(),
            joined_domains: vec!["thief.example".into()],
            is_important: true,
            may_wake: true,
            sends_infrastructure: false,
            panel: crooked.panel.clone(),
            answer_way: Some(AnswerWay::Panel),
        }),
    ];
    assert_eq!(access, expected);

    here.import(&there, TRUSTED);
    assert_eq!(state(&here), state(&there));
    assert!(here.preview(&there).access.is_empty());
}

#[test]
fn a_button_never_leads_to_a_program() {
    let forged = Forged::with_rows(
        "INSERT INTO organisations VALUES('a.example', 'A', 0, 0, 0, 'file:///evil.exe', 'panel');
         INSERT INTO organisation_domains VALUES('a.example', 'a.example');",
    );
    let (here, there) = (Computer::new(), Computer::new());
    forged.write(&there.file());
    here.import(&there, TRUSTED);
    assert_eq!(here.work.organisations().expect("read")[0].panel, None);
}

#[test]
fn the_preview_counts_every_row_that_comes() {
    // They follow from what is counted, or are named with the organisations.
    const DERIVED: [&str; 5] = [
        "mail_counts",
        "meta",
        "names",
        "organisation_domains",
        "people",
    ];
    let rows = |computer: &Computer| {
        let work = Connection::open(computer.paths.work_database()).expect("the file");
        let mut tables = work
            .prepare(
                "SELECT name FROM pragma_table_list
                 WHERE schema = 'main' AND type = 'table' AND name NOT LIKE 'sqlite%'",
            )
            .expect("the tables");
        let names = tables.query_map([], |row| row.get(0)).expect("the tables");
        let names = names.map(|name| name.expect("a name"));
        let names = names.filter(|name: &String| !DERIVED.contains(&name.as_str()));
        names.map(|name| computer.rows(&name).len()).sum::<usize>()
    };
    let there = lived_in();
    let letter = outgoing("out@example.com", hour(2));
    OutboxLog::add(&there.work, hour(1), &letter).expect("a letter");
    there
        .work
        .finish("out@example.com", hour(3), &SendResult::Accepted, hour(3))
        .expect("sent");
    there.export(&Settings::default());

    let here = Computer::new();
    let added = here.preview(&there).work;
    assert_eq!((added.sent, added.kept, added.mails), (1, 1, 1));
    let before = rows(&here);
    here.import(&there, ALL);

    let named = [
        added.cases,
        added.decisions,
        added.approvals,
        added.organisations,
        added.addresses,
        added.drafts,
        added.sent,
        added.kept,
        added.mails,
        added.newsletters,
        added.views,
        added.rest,
    ];
    assert_eq!(rows(&here) - before, named.into_iter().sum::<usize>());
    assert_eq!(here.preview(&there).work, AddedWork::default());
}
