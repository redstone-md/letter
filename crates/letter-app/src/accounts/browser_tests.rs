//! Gmail with a registration that is built in, up to the page of Google.

use std::{
    collections::HashMap,
    io::{Read, Write},
    net::TcpStream,
    sync::Arc,
};

use gpui::{Entity, TestAppContext, prelude::*};
use letter_accounts::{Account, MailProvider, SignIn};
use letter_import::ImportedAccounts;
use letter_mail::FailureKind;
use letter_settings::Settings;
use url::Url;

use super::{
    AccountForm, Move, ProviderChoice, import_list::ImportList, import_tests::wait, reason_words,
};
use crate::{
    app::{registrations::stand_in::StandIn, services::Services},
    session::Session,
};

const ID: &str = "1-invented.apps.googleusercontent.com";

fn session(cx: &mut TestAppContext) -> (tempfile::TempDir, Entity<Session>) {
    session_with(Settings::default(), cx)
}

fn session_with(
    settings: Settings,
    cx: &mut TestAppContext,
) -> (tempfile::TempDir, Entity<Session>) {
    cx.executor().allow_parking();
    let home = tempfile::tempdir().expect("a folder");
    let services = Services::in_home(home.path()).expect("services");
    services
        .accounts
        .save(account("eva@host.example"))
        .expect("saved");
    let session = cx.new(|cx| Session::new(Arc::new(services), settings, cx));
    (home, session)
}

fn account(address: &str) -> Account {
    Account::from_address("Mira", address).expect("an account")
}

/// A mailbox on a company's domain that Google keeps.
fn at_work(address: &str, username: &str) -> Account {
    let google = MailProvider::of_address("x@gmail.com").expect("Gmail");
    let (imap, smtp) = google.endpoints(username);
    Account::new("Mira", address, imap, smtp).expect("an account")
}

fn list_of(
    accounts: Vec<Account>,
    session: Entity<Session>,
    cx: &mut TestAppContext,
) -> Entity<ImportList> {
    let list = cx.new(|cx| ImportList::new(session, cx));
    list.update(cx, |list, cx| {
        let found = ImportedAccounts {
            source: "Other",
            with_password: accounts.iter().map(|it| it.id.clone()).collect(),
            accounts,
            ..ImportedAccounts::default()
        };
        list.take_in(vec![Ok(found)], cx);
        list.bring_over(cx);
    });
    list
}

/// What the page that was opened last was asked.
fn asked(cx: &TestAppContext) -> HashMap<String, String> {
    let page = Url::parse(&cx.opened_url().expect("a page")).expect("an address");
    assert_eq!(page.host_str(), Some("accounts.google.com"));
    page.query_pairs().into_owned().collect()
}

/// Comes back from the page as if "Cancel" had been pressed there.
fn decline(asked: &HashMap<String, String>) {
    let port = asked["redirect_uri"].rsplit(':').next().expect("a port");
    let mut browser = TcpStream::connect(format!("127.0.0.1:{port}")).expect("an open port");
    let state = &asked["state"];
    let request = format!("GET /?error=access_denied&state={state} HTTP/1.1\r\nhost: x\r\n\r\n");
    browser.write_all(request.as_bytes()).expect("sent");
    browser.read_to_string(&mut String::new()).expect("a page");
}

#[gpui::test]
fn gmail_has_one_way_that_opens_the_page_of_google(cx: &mut TestAppContext) {
    let _built_in = StandIn::new(&format!("https://{ID}/"));
    let (_home, session) = session(cx);
    let form = cx.new(|cx| AccountForm::new(session.clone(), cx));
    form.update(cx, |form, cx| {
        form.set_card(true, cx);
        form.begin(ProviderChoice::of_address("a@gmail.com"), "@gmail.com", cx);
        assert!(form.has_one_way(cx));
        form.address
            .update(cx, |field, cx| field.set_text("ann@gmail.com", cx));
        form.submit(cx);
        assert!(form.is_waiting(cx));
    });
    let page = asked(cx);
    assert_eq!(page["client_id"], ID);
    assert_eq!(page["login_hint"], "ann@gmail.com");

    decline(&page);
    wait(cx, |cx| form.read_with(cx, |form, _| !form.is_checking));
    form.read_with(cx, |form, cx| {
        let words = &form.refusal.as_ref().expect("a refusal").words;
        assert!(words.contains("Google"), "{words}");
        assert!(!form.is_waiting(cx));
    });

    // An app password that was refused leads to the same button.
    form.update(cx, |form, cx| form.renew(account("ann@gmail.com"), cx));
    form.read_with(cx, |form, cx| {
        assert_eq!(form.service(cx), SignIn::Google);
        assert!(!form.is_checking && !form.wants_password);
    });

    // Google asks in the name that opened the mailbox until now.
    let work = at_work("info@firm.example", "ann@firm.example");
    let words = reason_words(FailureKind::AppPasswordNeeded, [&work]);
    assert!(words.contains("Google"), "{words}");
    form.update(cx, |form, cx| {
        form.session.clone().update(cx, |session, cx| {
            session.keep_accounts(vec![work.clone()], cx);
        })
    });
    form.update(cx, |form, cx| {
        form.renew(work, cx);
        assert_eq!(form.service(cx), SignIn::Google);
        form.connect(cx);
    });
    assert_eq!(asked(cx)["login_hint"], "ann@firm.example");

    // Google may receive the mail of a domain that is kept elsewhere.
    form.update(cx, |form, cx| {
        let mut own = at_work("ann@firm.example", "ann@firm.example");
        own.imap.host = "imap.firm.example".into();
        form.renew(own, cx);
        assert_eq!(form.service(cx), SignIn::Password);
    });
}

#[gpui::test]
fn an_unusable_registration_is_told_on_the_form(cx: &mut TestAppContext) {
    let (_home, session) = session(cx);
    let form = cx.new(|cx| AccountForm::new(session, cx));
    let press = |id: &str, cx: &mut TestAppContext| {
        form.update(cx, |form, cx| {
            form.choose(Some(SignIn::Google), cx);
            form.client_id
                .update(cx, |field, cx| field.set_text(id, cx));
        });
        cx.run_until_parked();
        form.update(cx, |form, cx| form.connect(cx));
        cx.run_until_parked();
    };
    press("", cx);
    form.read_with(cx, |form, _| {
        assert!(!form.is_checking && form.refusal.is_some());
    });
    press("my-secret", cx);
    form.read_with(cx, |form, _| {
        assert!(!form.is_checking && form.is_id_wrong);
    });
    assert_eq!(cx.opened_url(), None);
    press(&format!(" http://{ID} "), cx);
    assert_eq!(asked(cx)["client_id"], ID);
}

#[gpui::test]
fn one_press_leads_through_every_gmail_mailbox(cx: &mut TestAppContext) {
    let _built_in = StandIn::new(ID);
    let (_home, session) = session(cx);
    let accounts = ["ann@gmail.com", "bob@gmail.com"].map(account).to_vec();
    let list = list_of(accounts, session, cx);
    list.update(cx, |list, cx| {
        // Saved passwords of Gmail are not even read.
        assert!(!list.brings_passwords());
        assert!(
            list.found(cx)
                .iter()
                .all(|it| it.state == Move::NeedsBrowser)
        );
        list.sign_in(SignIn::Google, cx);
        assert_eq!(list.found(cx)[1].state, Move::Queued);
    });
    let first = asked(cx);
    assert_eq!(first["login_hint"], "ann@gmail.com");
    decline(&first);
    wait(cx, |cx| asked(cx)["login_hint"] == "bob@gmail.com");
    list.update(cx, |list, cx| {
        let found = list.found(cx);
        assert!(found[0].fault.is_some());
        assert_eq!(found[1].state, Move::Checking);
        list.stop_sign_in(cx);
    });
    wait(cx, |cx| {
        list.read_with(cx, |list, cx| {
            list.found(cx)
                .iter()
                .all(|it| it.state == Move::NeedsBrowser)
        })
    });
}

#[gpui::test]
fn a_mailbox_that_nobody_signs_in_to_holds_up_no_other(cx: &mut TestAppContext) {
    let _built_in = StandIn::new(ID);
    let (_home, session) = session(cx);
    let accounts = vec![
        account("ann@gmail.com"),
        at_work("info@firm.example", "bob@firm.example"),
    ];
    let list = list_of(accounts, session, cx);
    list.update(cx, |list, cx| {
        list.sign_in(SignIn::Google, cx);
        assert!(list.can_skip());
        list.skip_sign_in(cx);
    });
    // The login that the other program used, and not the address.
    wait(cx, |cx| asked(cx)["login_hint"] == "bob@firm.example");
    let is_over = |cx: &mut TestAppContext| list.read_with(cx, |list, cx| !list.is_signing_in(cx));
    list.update(cx, |list, cx| {
        assert!(!list.can_skip());
        list.stop_sign_in(cx);
    });
    wait(cx, is_over);
    // Both were left once. Now the first one is stopped again.
    for hint in ["ann@gmail.com", "bob@firm.example"] {
        list.update(cx, |list, cx| list.sign_in(SignIn::Google, cx));
        assert_eq!(asked(cx)["login_hint"], hint);
        list.update(cx, ImportList::stop_sign_in);
        wait(cx, |cx| {
            list.read_with(cx, |list, cx| {
                list.found(cx)
                    .iter()
                    .all(|it| it.state == Move::NeedsBrowser)
            })
        });
    }
}

#[gpui::test]
fn the_registration_of_the_build_goes_before_an_own_one(cx: &mut TestAppContext) {
    let _built_in = StandIn::new(ID);
    let mut settings = Settings::default();
    settings.sign_in.google_client_id = "https://2-own.apps.googleusercontent.com".into();
    settings.sign_in.google_client_secret = "mistyped".into();
    let (_home, session) = session_with(settings, cx);
    let form = cx.new(|cx| AccountForm::new(session, cx));
    form.update(cx, |form, cx| {
        form.address
            .update(cx, |field, cx| field.set_text("ann@gmail.com", cx));
        form.connect(cx);
    });
    assert_eq!(asked(cx)["client_id"], ID);
}
