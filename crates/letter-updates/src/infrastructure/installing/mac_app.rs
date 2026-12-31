use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

use tempfile::TempDir;

use super::{Handover, mac_tools::MacTools};
use crate::{application::updates::CompleteFile, domain::error::UpdateError};

const NAME: &str = "Letter.app";
/// As in `crates/letter-app/Cargo.toml`.
const IDENTIFIER: &str = "md.redstone.letter";

/// The application folder that lies on the disk.
pub(super) struct MacApp {
    app: PathBuf,
}

impl MacApp {
    /// The one that this program was started from.
    pub fn running() -> Option<Self> {
        Self::around(&env::current_exe().ok()?)
    }

    fn around(program: &Path) -> Option<Self> {
        let app = program
            .ancestors()
            .find(|folder| folder.extension().is_some_and(|it| it == "app"))?;
        Some(Self {
            app: app.to_path_buf(),
        })
    }

    /// A disk image, and the copy that macOS runs in place of a downloaded
    /// application, are no places to install to.
    fn is_borrowed(&self) -> bool {
        self.app.starts_with("/Volumes")
            || self
                .app
                .components()
                .any(|part| part.as_os_str() == "AppTranslocation")
    }

    /// Puts the application of the image where this one lies. Where Letter may
    /// not do that, the user does it with the open image.
    pub fn replace(
        &self,
        file: &CompleteFile,
        tools: &dyn MacTools,
    ) -> Result<Handover, UpdateError> {
        let by_hand = Handover::Open(file.path.clone());
        let Some(folder) = self.app.parent().filter(|_| !self.is_borrowed()) else {
            return Ok(by_hand);
        };
        // Beside the application, because only on one disk a folder takes the
        // place of another in one step.
        let desk = tempfile::Builder::new()
            .prefix(".letter-update-")
            .tempdir_in(folder);
        let desk = match desk {
            Ok(desk) => desk,
            Err(error) if is_forbidden(&error) => return Ok(by_hand),
            Err(error) => return Err(UpdateError::disk(folder)(error)),
        };
        let new = desk.path().join(NAME);
        self.bring(file, &new, tools)?;
        match self.exchange(&new, desk) {
            Err(UpdateError::Disk { source, .. }) if is_forbidden(&source) => Ok(by_hand),
            Err(error) => Err(error),
            Ok(()) => Ok(Handover::StartAgain(self.app.clone())),
        }
    }

    fn bring(
        &self,
        file: &CompleteFile,
        new: &Path,
        tools: &dyn MacTools,
    ) -> Result<(), UpdateError> {
        let place =
            TempDir::with_prefix("letter-image-").map_err(UpdateError::disk(env::temp_dir()))?;
        tools.mount(&file.path, place.path())?;
        let app = place.path().join(NAME);
        let copied = check(&app, file, tools).and_then(|()| tools.copy(&app, new));
        if let Err(error) = tools.unmount(place.path()) {
            tracing::warn!(%error, "the image of the new version stays mounted");
        }
        copied?;
        check(new, file, tools)
    }

    /// The old application is gone only after the new one stands.
    fn exchange(&self, new: &Path, desk: TempDir) -> Result<(), UpdateError> {
        let old = desk.path().join("old");
        fs::rename(&self.app, &old).map_err(UpdateError::disk(&self.app))?;
        if let Err(error) = fs::rename(new, &self.app) {
            if let Err(error) = fs::rename(&old, &self.app) {
                let kept = desk.keep();
                tracing::error!(%error, folder = %kept.display(), "the old version lies here");
            }
            return Err(UpdateError::disk(&self.app)(error));
        }
        Ok(())
    }
}

/// Whether this is Letter in the expected version, and whole.
fn check(app: &Path, file: &CompleteFile, tools: &dyn MacTools) -> Result<(), UpdateError> {
    let expected = [
        ("CFBundleIdentifier", IDENTIFIER.to_owned()),
        ("CFBundleShortVersionString", file.version.to_string()),
    ];
    for (key, value) in expected {
        let found = tools.fact(app, key)?;
        if found != value {
            return Err(UpdateError::WrongContent(format!("{key} is {found:?}")));
        }
    }
    tools.check_seal(app)
}

fn is_forbidden(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem
    )
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use semver::Version;

    use super::*;

    /// An "image" is a folder, and the files of an "application" hold its facts.
    #[derive(Default)]
    struct FakeTools {
        is_broken: bool,
        mounted: RefCell<Vec<PathBuf>>,
    }

    impl MacTools for FakeTools {
        fn mount(&self, image: &Path, place: &Path) -> Result<(), UpdateError> {
            self.mounted.borrow_mut().push(place.to_path_buf());
            self.copy(&image.join(NAME), &place.join(NAME))
        }

        fn unmount(&self, place: &Path) -> Result<(), UpdateError> {
            self.mounted.borrow_mut().retain(|it| it != place);
            Ok(())
        }

        fn copy(&self, from: &Path, to: &Path) -> Result<(), UpdateError> {
            fs::create_dir(to).map_err(UpdateError::disk(to))?;
            for key in ["CFBundleIdentifier", "CFBundleShortVersionString"] {
                fs::copy(from.join(key), to.join(key)).map_err(UpdateError::disk(to))?;
            }
            Ok(())
        }

        fn check_seal(&self, _: &Path) -> Result<(), UpdateError> {
            if self.is_broken {
                return Err(UpdateError::WrongContent("the seal".to_owned()));
            }
            Ok(())
        }

        fn fact(&self, app: &Path, key: &str) -> Result<String, UpdateError> {
            fs::read_to_string(app.join(key)).map_err(UpdateError::disk(app))
        }
    }

    fn make_app(folder: &Path, version: &str) -> PathBuf {
        let app = folder.join(NAME);
        fs::create_dir_all(&app).expect("a folder");
        fs::write(app.join("CFBundleIdentifier"), IDENTIFIER).expect("a file");
        fs::write(app.join("CFBundleShortVersionString"), version).expect("a file");
        app
    }

    struct Home {
        _folder: TempDir,
        installed: MacApp,
        file: CompleteFile,
    }

    impl Home {
        fn new(offered: &str, version_inside: &str) -> Self {
            let folder = TempDir::new().expect("a folder");
            let image = folder.path().join("letter.dmg");
            make_app(&image, version_inside);
            let app = make_app(&folder.path().join("Applications"), "1.0.0");
            Self {
                installed: MacApp::around(&app.join("Contents/MacOS/letter")).expect("an app"),
                file: CompleteFile {
                    path: image,
                    version: Version::parse(offered).expect("a version"),
                },
                _folder: folder,
            }
        }

        fn version(&self) -> String {
            let fact = FakeTools::default().fact(&self.installed.app, "CFBundleShortVersionString");
            fact.expect("an application")
        }

        /// What stands beside the application afterwards.
        fn neighbours(&self) -> usize {
            let folder = self.installed.app.parent().expect("a folder");
            fs::read_dir(folder).expect("entries").count()
        }
    }

    #[test]
    fn the_new_application_takes_the_place_of_the_old_one() {
        let (home, tools) = (Home::new("1.1.0", "1.1.0"), FakeTools::default());
        let handover = home.installed.replace(&home.file, &tools).expect("done");
        assert_eq!(handover, Handover::StartAgain(home.installed.app.clone()));
        assert_eq!((home.version(), home.neighbours()), ("1.1.0".into(), 1));
        assert!(tools.mounted.borrow().is_empty());
    }

    #[test]
    fn an_image_that_holds_something_else_changes_nothing() {
        let broken = FakeTools {
            is_broken: true,
            ..FakeTools::default()
        };
        for (inside, tools) in [("0.9.0", FakeTools::default()), ("1.1.0", broken)] {
            let home = Home::new("1.1.0", inside);
            let error = home.installed.replace(&home.file, &tools);
            assert!(
                matches!(error, Err(UpdateError::WrongContent(_))),
                "{error:?}"
            );
            assert_eq!((home.version(), home.neighbours()), ("1.0.0".into(), 1));
            assert!(tools.mounted.borrow().is_empty());
        }
    }

    #[test]
    fn where_letter_may_not_write_the_user_does_it() {
        let file = CompleteFile {
            path: "/tmp/letter.dmg".into(),
            version: Version::new(1, 1, 0),
        };
        for program in [
            "/Volumes/Letter/Letter.app/Contents/MacOS/letter",
            "/private/var/folders/a/AppTranslocation/b/d/Letter.app/Contents/MacOS/letter",
        ] {
            let app = MacApp::around(Path::new(program)).expect("an app");
            let handover = app
                .replace(&file, &FakeTools::default())
                .expect("an answer");
            assert_eq!(handover, Handover::Open(file.path.clone()), "{program}");
        }
    }
}
