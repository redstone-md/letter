//! Who is greeted, what a closed window loses, and the tour by key and mouse.

use std::path::Path;

use letter_accounts::{Account, Endpoint, Security};
use letter_settings::SetupStep;

use super::*;
use crate::session::{Layer, TourStop};

/// Letter in a folder, with what an earlier run left there.
fn begin(home: &Path, cx: &mut TestAppContext) -> Entity<Session> {
    cx.executor().allow_parking();
    let services = Services::in_home(home).expect("services");
    let settings = services.settings_file.load().expect("settings");
    cx.new(|cx| Session::new(Arc::new(services), settings, cx))
}

fn mailbox() -> Account {
    let server = || Endpoint::new("127.0.0.1", 1, Security::Plain, "mira@host.example");
    Account::new("Mira", "mira@host.example", server(), server()).expect("an account")
}

#[gpui::test]
fn only_somebody_new_is_greeted(cx: &mut TestAppContext) {
    let layer_of = |session: &Entity<Session>, cx: &TestAppContext| {
        session.read_with(cx, |session, _| session.welcome.layer)
    };
    let home = tempfile::tempdir().expect("a folder");
    let session = begin(home.path(), cx);
    assert_eq!(layer_of(&session, cx), Some(Layer::Opening));

    // The intro was seen and the window closed.
    session.update(cx, Session::note_intro);
    let session = begin(home.path(), cx);
    assert_eq!(layer_of(&session, cx), None);
    session.read_with(cx, |session, _| {
        assert!(session.unfinished_step().is_none())
    });

    // Whoever used Letter before it had a welcome.
    let home = tempfile::tempdir().expect("a folder");
    let services = Services::in_home(home.path()).expect("services");
    services.accounts.save(mailbox()).expect("saved");
    let session = begin(home.path(), cx);
    assert_eq!(layer_of(&session, cx), None);

    // A file that cannot be read is no sign of somebody new.
    let services = Services::in_home(home.path()).expect("services");
    std::fs::write(services.paths.accounts_file(), "[[").expect("written");
    let session = begin(home.path(), cx);
    assert_eq!(layer_of(&session, cx), None);
}

#[gpui::test]
fn the_step_survives_a_closed_window(cx: &mut TestAppContext) {
    let home = tempfile::tempdir().expect("a folder");
    let session = begin(home.path(), cx);
    session.update(cx, |session, cx| {
        session.enter_setup(SetupStep::Alerts, cx);
    });

    let session = begin(home.path(), cx);
    session.update(cx, |session, cx| {
        assert_eq!(session.welcome.layer, None);
        assert_eq!(session.unfinished_step(), Some(SetupStep::Alerts));
        session.go_on_with_setup(cx);
        let layer = Some(Layer::Setup(SetupStep::Alerts));
        assert_eq!(session.welcome.layer, layer);
        session.end_setup(cx);
    });

    let session = begin(home.path(), cx);
    session.read_with(cx, |session, _| {
        assert_eq!(session.unfinished_step(), None);
    });
}

#[gpui::test]
fn the_tour_is_offered_after_a_quick_setting_up(cx: &mut TestAppContext) {
    let home = tempfile::tempdir().expect("a folder");
    let session = begin(home.path(), cx);
    session.update(cx, |session, cx| {
        session.note_intro(cx);
        session.enter_setup(SetupStep::Watch, cx);
        assert!(!session.wants_word_on_tour());
        session.end_setup(cx);
        assert!(session.wants_word_on_tour());
        session.note_tour(cx);
        assert!(!session.wants_word_on_tour());
    });
}

#[gpui::test]
fn any_key_ends_the_intro(cx: &mut TestAppContext) {
    for key in ["x", "escape", "tab", "down"] {
        let home = tempfile::tempdir().expect("a folder");
        let session = begin(home.path(), cx);
        cx.update(bind_keys);
        let shown = session.clone();
        let (_, cx) = cx.add_window_view(|window, cx| Workspace::new(shown, window, cx));
        session.update(cx, |session, _| session.welcome.plays = true);
        cx.simulate_keystrokes(key);
        session.read_with(cx, |session, _| {
            assert!(!session.welcome.plays, "after {key}");
            assert!(session.settings.welcome.intro);
            assert_eq!(session.welcome.layer, Some(Layer::Opening), "after {key}");
        });
    }
}

#[gpui::test]
fn the_tour_goes_on_by_key_and_by_mouse(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle_board(&session, cx);
    for by_mouse in [false, true] {
        session.update(cx, Session::begin_tour);
        cx.run_until_parked();
        sleep(BURST + BURST / 4);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let stop = |session: &Session| session.tour.stop;
        assert_eq!(
            session.read_with(cx, |it, _| stop(it)),
            Some(TourStop::Done)
        );

        sleep(BURST + BURST / 4);
        if by_mouse {
            let done = cx.debug_bounds("tour Done").expect("the button");
            cx.simulate_click(done.center(), gpui::Modifiers::default());
        } else {
            cx.simulate_keystrokes("d");
        }
        wait_for(&session, cx, |it| stop(it) == Some(TourStop::Undo));
        assert_eq!(
            session.read_with(cx, |it, _| stop(it)),
            Some(TourStop::Undo)
        );

        sleep(BURST + BURST / 4);
        cx.simulate_keystrokes("secondary-z");
        wait_for(&session, cx, |it| stop(it) == Some(TourStop::Unclear));
        assert_eq!(
            session.read_with(cx, |it, _| stop(it)),
            Some(TourStop::Unclear)
        );
    }
}
