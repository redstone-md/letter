use std::{sync::Arc, thread::sleep, time::Duration};

use gpui::{Entity, TestAppContext, prelude::*};
use letter_accounts::{Account, Endpoint, SecretKey, Security};
use letter_settings::{SavedReply, Settings};

use super::{Asking, DataState, ImportStage, Importing};
use crate::{
    app::services::Services,
    session::{Session, writing::SavedReplies},
};

fn letter_in(home: &std::path::Path, cx: &mut TestAppContext) -> Entity<Session> {
    let services = Arc::new(Services::in_home(home).expect("services"));
    cx.new(|cx| Session::new(services, Settings::default(), cx))
}

/// Files are read and written by other threads.
fn wait_for(
    session: &Entity<Session>,
    cx: &mut TestAppContext,
    is_there: impl Fn(&DataState) -> bool,
) {
    wait_until(session, cx, |session| {
        session.area::<DataState>().is_some_and(&is_there)
    });
}

fn wait_until(
    session: &Entity<Session>,
    cx: &mut TestAppContext,
    is_there: impl Fn(&Session) -> bool,
) {
    for _ in 0..500 {
        cx.run_until_parked();
        if session.read_with(cx, |session, _| is_there(session)) {
            return;
        }
        sleep(Duration::from_millis(20));
    }
    panic!("it never came");
}

fn stage(state: &DataState) -> Option<&ImportStage> {
    match state.asking.as_ref()? {
        Asking::Import(Importing { stage, .. }) => Some(stage),
        Asking::GoBack(_) => None,
    }
}

/// The file names the servers, so an old password must not go there.
#[gpui::test]
fn an_import_shows_the_accounts_first_and_forgets_their_old_passwords(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let (there, here) = (tempfile::tempdir(), tempfile::tempdir());
    let (there, here) = (there.expect("a home"), here.expect("a home"));
    let server = Endpoint {
        host: "127.0.0.1".into(),
        port: 1,
        security: Security::Tls,
        username: "ops@example.com".into(),
    };
    let account = Account::new("Ops", "ops@example.com", server.clone(), server);
    let account = account.expect("an account");
    let file = there.path().join("all.letter");

    let old = letter_in(there.path(), cx);
    old.update(cx, |session, cx| {
        session
            .services
            .accounts
            .save(account.clone())
            .expect("saved");
        let reply = SavedReply {
            name: "Opening hours".into(),
            text: "We are open until six.".into(),
            ..SavedReply::default()
        };
        session.services.replies.add(reply).expect("a reply");
        session.export_to(file.clone(), cx);
    });
    wait_for(&old, cx, |state| matches!(state.exported, Some(Ok(_))));

    let new = letter_in(here.path(), cx);
    let key = SecretKey::account(&account.id);
    let secrets = new.read_with(cx, |session, _| session.services.secrets.clone());
    secrets.set(&key, "old password".into()).expect("stored");
    new.update(cx, |session, cx| session.look_into(file, cx));
    wait_for(&new, cx, |state| {
        matches!(stage(state), Some(ImportStage::Asking(_, preview))
            if preview.new_accounts.len() == 1)
    });
    new.read_with(cx, |session, _| assert!(session.accounts.is_empty()));
    secrets.get(&key).expect("nothing has changed yet");

    new.update(cx, Session::apply_import);
    wait_for(
        &new,
        cx,
        |state| matches!(stage(state), Some(ImportStage::Done(accounts)) if accounts.len() == 1),
    );
    secrets.get(&key).expect_err("the old password is gone");
    new.read_with(cx, |session, _| {
        assert_eq!(session.accounts[0].address, "ops@example.com");
        assert!(session.first_look().is_some());
    });
    wait_until(&new, cx, |session| {
        let replies = session.area::<SavedReplies>();
        replies.is_some_and(|replies| replies.list.len() == 1)
    });
}
