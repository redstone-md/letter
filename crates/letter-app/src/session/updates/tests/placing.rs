//! What becomes of the installation while Letter goes on, stays or ends.

use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

use futures::channel::mpsc::unbounded;
use gpui::TestAppContext;
use letter_updates::{Handover, HeldFile, Start, UpdateError, Version};

use super::{Placing, open, open_with};
use crate::{
    app::{presence::Wish, updates::Installer},
    session::Session,
};

/// Works until the test sends something, as the setup of Windows does until
/// Letter has ended.
fn slow_installer() -> (Arc<Installer>, mpsc::Sender<()>, Arc<AtomicBool>) {
    let (end, ended) = mpsc::channel();
    let (ended, is_over) = (Mutex::new(ended), Arc::new(AtomicBool::default()));
    let over = is_over.clone();
    let installer = move |_: &HeldFile, _| {
        let waiting = ended.lock().expect("one installation");
        let _late = waiting.recv_timeout(Duration::from_secs(20));
        over.store(true, Ordering::SeqCst);
        Err(UpdateError::Tool {
            program: "the setup program",
            reason: "it was sent away".to_owned(),
        })
    };
    (Arc::new(installer), end, is_over)
}

#[gpui::test]
fn letter_ends_while_the_setup_waits_for_that(cx: &mut TestAppContext) {
    let (installer, _end, is_over) = slow_installer();
    let mut desk = open_with(cx, Start::Usual, installer);
    desk.bring_the_file();
    desk.act(Session::install_update);
    desk.wait_for(|session| session.updates.placing == Placing::Working);

    let read = |session: &Session, _: &gpui::App| Arc::downgrade(&session.services);
    let services = desk.session.read_with(desk.cx, read);
    desk.cx.update(|window, _| window.remove_window());
    drop(desk.session);
    // Entities go after an update.
    desk.cx.cx.update(|_| ());
    desk.cx.run_until_parked();
    assert!(services.upgrade().is_none(), "somebody keeps the services");
    assert!(!is_over.load(Ordering::SeqCst), "Letter waited for it");
}

#[gpui::test]
fn an_answer_during_the_installation_waits_for_its_end(cx: &mut TestAppContext) {
    let (installer, end, _) = slow_installer();
    let mut desk = open_with(cx, Start::Usual, installer);
    desk.bring_the_file();
    desk.act(Session::install_update);
    desk.session.update(desk.cx, |session, cx| {
        session.updates.take_offer(None);
        assert_eq!(session.updates.placing, Placing::Working);
        assert!(session.updates.offer.is_some());
        session.check_for_update(cx);
        assert!(!session.updates.is_asking, "it could not use the answer");
    });
    // Only a file that was held is being installed.
    end.send(()).expect("the installation waits");
    desk.wait_for(|session| session.updates.placing == Placing::NotBegun);
    let is_offered = |session: &Session, _: &gpui::App| session.updates.offer.is_some();
    assert!(!desk.session.read_with(desk.cx, is_offered));
}

#[gpui::test]
fn who_stays_with_a_letter_restarts_only_by_the_button(cx: &mut TestAppContext) {
    let program = PathBuf::from("/Applications/Letter.app");
    let new = program.clone();
    let installer = Arc::new(move |_: &HeldFile, _| Ok(Handover::StartAgain(new.clone())));
    let mut desk = open_with(cx, Start::Usual, installer);
    let (wishes, mut wished) = unbounded();
    desk.session
        .update(desk.cx, |session, _| session.presence.wishes = Some(wishes));
    desk.bring_the_file();
    desk.act(Session::install_update);
    desk.wait_for(|session| session.updates.successor().is_some());
    assert_eq!(wished.try_recv().ok(), Some(Wish::Quit));

    // The end brought the question about a letter, and the user stays.
    desk.act(Session::stay_with_letters);
    desk.act(Session::put_off_update);
    desk.session.read_with(desk.cx, |session, _| {
        let placed = Placing::Placed(Some(program.clone()));
        assert_eq!(session.updates.placing, placed);
        assert_eq!(session.updates.successor(), None, "an end is an end");
    });
    desk.act(Session::restart_for_update);
    desk.cx.run_until_parked();
    assert_eq!(wished.try_recv().ok(), Some(Wish::Quit));
    let successor = |session: &Session, _: &gpui::App| session.updates.successor();
    assert_eq!(desk.session.read_with(desk.cx, successor), Some(program));
}

#[gpui::test]
fn a_file_that_is_gone_is_named_and_can_be_fetched_again(cx: &mut TestAppContext) {
    let mut desk = open(cx);
    desk.bring_the_file();
    let path = |session: &Session, _: &gpui::App| session.updates.ready.clone();
    let file = desk.session.read_with(desk.cx, path).expect("the file");
    std::fs::remove_file(file.path).expect("removed");
    desk.act(Session::install_update);
    desk.wait_for(|session| matches!(session.updates.fault, Some(UpdateError::Gone { .. })));
    desk.act(Session::download_update);
    desk.wait_for(|session| session.updates.ready.is_some() && session.updates.fault.is_none());
}

#[gpui::test]
fn the_next_start_names_a_version_that_never_came(cx: &mut TestAppContext) {
    let start = Start::NotPlaced(Version::new(9, 0, 0));
    let mut desk = open_with(cx, start, Arc::new(|_: &HeldFile, _| Ok(Handover::End)));
    desk.wait_for(|session| matches!(session.updates.fault, Some(UpdateError::NotPlaced { .. })));
}
