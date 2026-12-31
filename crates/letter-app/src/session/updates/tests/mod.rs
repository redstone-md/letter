mod offering;
mod placing;

use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};

use async_trait::async_trait;
use chrono::Utc;
use futures::{StreamExt as _, stream};
use gpui::{Entity, TestAppContext, VisualTestContext, prelude::*};
use letter_mail::{Address, Draft};
use letter_settings::Settings;
use letter_updates::{
    Body, Checksum, HeldFile, Installation, Listing, Release, ReleaseFile, ReleaseSource,
    SUMS_FILE, Setup, SourceError, Start, SystemClock, UpdateError, Updates, Version,
};
use tempfile::TempDir;

use super::{Obstacle, Placing, download::COUNTING};
use crate::{
    app::{
        keys::bind_keys,
        services::Services,
        updates::{Installer, Updater},
    },
    session::{
        Session,
        writing::{Letter, Sending, Slot},
    },
    workspace::{Workspace, tests::settle},
};

const PROGRAM: &[u8] = b"the new Letter";

/// One release, whose file can be exchanged for another or never end.
#[derive(Default)]
struct Shelf {
    is_exchanged: AtomicBool,
    is_endless: AtomicBool,
    /// Somebody waits for the file that never ends.
    is_awaited: AtomicBool,
    /// The last number of the version.
    patch: AtomicU64,
}

impl Shelf {
    fn version(&self) -> Version {
        Version::new(9, 0, self.patch.load(Ordering::Relaxed))
    }
}

fn program_name(version: &Version) -> String {
    Installation::MacApp.file_of(version)
}

fn checksum(content: &[u8]) -> Checksum {
    Checksum::of(content).expect("it is in memory").0
}

fn sums(version: &Version) -> String {
    format!("{}  {}\n", checksum(PROGRAM), program_name(version))
}

#[async_trait]
impl ReleaseSource for Shelf {
    async fn releases(&self, _: Option<&str>) -> Result<Listing, SourceError> {
        let version = self.version();
        let file = |name: String, content: &[u8]| ReleaseFile {
            name,
            size: content.len() as u64,
            sha256: checksum(content),
        };
        let files = vec![
            file(program_name(&version), PROGRAM),
            file(SUMS_FILE.to_owned(), sums(&version).as_bytes()),
        ];
        let notes = "### Added\n\n- It flies.".to_owned();
        let release = Release::new(version, Utc::now(), notes, files);
        Ok(Listing::New {
            mark: None,
            releases: vec![release],
        })
    }

    async fn open(&self, version: &Version, name: &str) -> Result<Body, SourceError> {
        let content = if name == SUMS_FILE {
            sums(version).into_bytes()
        } else if self.is_exchanged.load(Ordering::Relaxed) {
            b"another Letter".to_vec()
        } else {
            PROGRAM.to_vec()
        };
        let is_endless = name != SUMS_FILE && self.is_endless.load(Ordering::Relaxed);
        if is_endless {
            self.is_awaited.store(true, Ordering::Relaxed);
            return Ok(stream::pending().boxed());
        }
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
    let no_installer = Arc::new(|_: &HeldFile, _| panic!("nothing is installed here"));
    open_with(cx, Start::Usual, no_installer)
}

fn open_with(cx: &mut TestAppContext, start: Start, installer: Arc<Installer>) -> Desk<'_> {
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
        start,
        installer,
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

    /// The offer may come from the disk while the question is still open, and
    /// until then nobody can ask again.
    fn find_the_offer(&mut self) {
        self.act(Session::check_for_update);
        self.wait_for(|session| session.updates.offer.is_some() && !session.updates.is_asking);
    }

    fn bring_the_file(&mut self) {
        self.find_the_offer();
        self.act(Session::download_update);
        self.wait_for(|session| session.updates.ready.is_some());
    }

    fn wait_for(&mut self, is_there: impl Fn(&Session) -> bool) {
        for _ in 0..50 {
            settle(&self.session, self.cx);
            if self
                .session
                .read_with(self.cx, |session, _| is_there(session))
            {
                break;
            }
            // The clock of a test stands, and a download that takes a moment to
            // reach the disk is only looked at again after a pause.
            self.cx.executor().advance_clock(COUNTING);
        }
        self.session.read_with(self.cx, |session, _| {
            let state = &session.updates;
            let faults = (&state.question_fault, &state.fault);
            assert!(is_there(session), "it never came: {faults:?}");
        });
    }
}

#[gpui::test]
fn an_update_waits_for_the_letter_that_goes_out(cx: &mut TestAppContext) {
    let mut desk = open(cx);
    settle(&desk.session, desk.cx);
    desk.bring_the_file();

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
    desk.find_the_offer();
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
        assert!(state.quiet_until.is_some() && state.offer.is_some() && state.fault.is_none());
    });

    // Letter runs on for days beside the clock.
    desk.session.update(desk.cx, |session, cx| {
        session.look_for_update(cx);
        assert!(session.updates.quiet_until.is_some(), "a minute later");
        session.updates.quiet_until = Some(Utc::now());
        session.look_for_update(cx);
        assert!(session.updates.quiet_until.is_none(), "the line is back");
    });
}

#[gpui::test]
fn a_download_goes_on_with_a_version_that_came_meanwhile(cx: &mut TestAppContext) {
    let mut desk = open(cx);
    desk.shelf.is_endless.store(true, Ordering::Relaxed);
    desk.find_the_offer();
    desk.act(Session::download_update);
    // Otherwise the first download may end before the newer version is there.
    let shelf = desk.shelf.clone();
    desk.wait_for(move |_| shelf.is_awaited.load(Ordering::Relaxed));

    desk.shelf.is_endless.store(false, Ordering::Relaxed);
    desk.shelf.patch.store(1, Ordering::Relaxed);
    desk.act(Session::check_for_update);
    let is_newest = |session: &Session| {
        let ready = session.updates.ready.as_ref();
        ready.is_some_and(|file| file.version == Version::new(9, 0, 1))
    };
    desk.wait_for(is_newest);
}
