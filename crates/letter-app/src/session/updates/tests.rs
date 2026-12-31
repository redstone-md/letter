use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use async_trait::async_trait;
use chrono::Utc;
use futures::{StreamExt as _, stream};
use gpui::{Entity, TestAppContext, VisualTestContext, prelude::*};
use letter_mail::{Address, Draft};
use letter_settings::Settings;
use letter_updates::{
    Body, Checksum, Installation, Listing, Release, ReleaseFile, ReleaseSource, SUMS_FILE, Setup,
    SourceError, SystemClock, UpdateError, Updates, Version,
};
use tempfile::TempDir;

use super::{Obstacle, Placing};
use crate::{
    app::{keys::bind_keys, services::Services, updates::Updater},
    session::{
        Session,
        writing::{Letter, Sending, Slot},
    },
    workspace::{
        Workspace,
        tests::{settle, wait_for},
    },
};

const PROGRAM: &[u8] = b"the new Letter";

/// One release, whose file can be exchanged for another.
#[derive(Default)]
struct Shelf {
    is_exchanged: AtomicBool,
}

fn program_name() -> String {
    Installation::MacApp.file_of(&Version::new(9, 0, 0))
}

fn checksum(content: &[u8]) -> Checksum {
    Checksum::of(content).expect("it is in memory").0
}

fn sums() -> String {
    format!("{}  {}\n", checksum(PROGRAM), program_name())
}

#[async_trait]
impl ReleaseSource for Shelf {
    async fn releases(&self, _: Option<&str>) -> Result<Listing, SourceError> {
        let file = |name: String, content: &[u8]| ReleaseFile {
            name,
            size: content.len() as u64,
            sha256: checksum(content),
        };
        let files = vec![
            file(program_name(), PROGRAM),
            file(SUMS_FILE.to_owned(), sums().as_bytes()),
        ];
        let notes = "### Added\n\n- It flies.".to_owned();
        let release = Release::new(Version::new(9, 0, 0), Utc::now(), notes, files);
        Ok(Listing::New {
            mark: None,
            releases: vec![release],
        })
    }

    async fn open(&self, _: &Version, name: &str) -> Result<Body, SourceError> {
        let content = if name == SUMS_FILE {
            sums().into_bytes()
        } else if self.is_exchanged.load(Ordering::Relaxed) {
            b"another Letter".to_vec()
        } else {
            PROGRAM.to_vec()
        };
        Ok(stream::iter([Ok(content.into())]).boxed())
    }
}

struct Desk<'a> {
    session: Entity<Session>,
    shelf: Arc<Shelf>,
    cx: &'a mut VisualTestContext,
    _folder: TempDir,
}

fn open(cx: &mut TestAppContext) -> Desk<'_> {
    cx.executor().allow_parking();
    let folder = TempDir::new().expect("a folder");
    let shelf = Arc::new(Shelf::default());
    let updates = Updates::new(Setup {
        source: shelf.clone(),
        clock: Arc::new(SystemClock),
        keys: None,
        running: Version::new(1, 0, 0),
        installation: Installation::MacApp,
        folder: folder.path().join("updates"),
    });
    let settings = Settings::default();
    let mut services = Services::demo(&settings).expect("sample mail");
    services.updates = Some(Updater {
        repository: "https://github.com/owner/letter".parse().expect("one"),
        updates: Arc::new(updates),
        arrived: None,
    });
    cx.update(bind_keys);
    let session = cx.new(|cx| Session::new(Arc::new(services), settings, cx));
    let shown = session.clone();
    let (_, cx) = cx.add_window_view(|window, cx| Workspace::new(shown, window, cx));
    Desk {
        session,
        shelf,
        cx,
        _folder: folder,
    }
}

impl Desk<'_> {
    fn act(&mut self, act: fn(&mut Session, &mut gpui::Context<Session>)) {
        self.session.update(self.cx, act);
    }

    fn wait_for(&mut self, is_there: impl Fn(&Session) -> bool) {
        wait_for(&self.session, self.cx, &is_there);
        let is_there = self
            .session
            .read_with(self.cx, |session, _| is_there(session));
        assert!(is_there, "it never came");
    }
}

#[gpui::test]
fn an_update_waits_for_the_letter_that_goes_out(cx: &mut TestAppContext) {
    let mut desk = open(cx);
    settle(&desk.session, desk.cx);
    desk.act(Session::check_for_update);
    desk.wait_for(|session| session.updates.offer.is_some());
    desk.act(Session::download_update);
    desk.wait_for(|session| session.updates.ready.is_some());

    // In its undo time, which the test does not wait out.
    desk.session.update(desk.cx, |session, cx| {
        let letter = Letter {
            account: session.accounts[0].id.clone(),
            answers: None,
            draft: Draft {
                to: Address::parse_list("ann@example.org"),
                subject: "Offer".into(),
                body: "Four hundred.".into(),
                ..Draft::default()
            },
            files: Vec::new(),
            follow_up: None,
            plan: None,
        };
        session.post(letter, Slot::default(), Sending::NewMail, cx, |_, _| {});
    });
    desk.wait_for(|session| session.obstacle().is_some());
    desk.act(Session::install_update);
    desk.session.read_with(desk.cx, |session, _| {
        let refused = Placing::Refused(Obstacle::Letter);
        assert_eq!(session.updates.placing, refused);
        assert!(session.updates.ready.is_some(), "and nothing is lost");
    });
}

#[gpui::test]
fn a_file_that_was_exchanged_is_refused_and_later_is_quiet(cx: &mut TestAppContext) {
    let mut desk = open(cx);
    desk.shelf.is_exchanged.store(true, Ordering::Relaxed);
    desk.act(Session::check_for_update);
    desk.wait_for(|session| session.updates.offer.is_some());
    desk.act(Session::download_update);
    desk.wait_for(|session| session.updates.fault.is_some());
    desk.session.read_with(desk.cx, |session, _| {
        let state = &session.updates;
        assert!(matches!(state.fault, Some(UpdateError::Changed { .. })));
        assert!(state.ready.is_none() && state.download.is_none());
    });

    desk.act(Session::put_off_update);
    desk.act(Session::check_for_update);
    desk.wait_for(|session| !session.updates.is_asking);
    desk.session.read_with(desk.cx, |session, _| {
        let state = &session.updates;
        assert!(state.is_put_off && state.offer.is_some() && state.fault.is_none());
    });
}
