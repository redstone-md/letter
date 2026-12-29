//! From a new key to a release that Letter accepts.

use std::{collections::BTreeMap, fs, path::Path};

use chrono::{DateTime, TimeDelta, Utc};
use letter_release::{KeyFile, NewRelease, ReleaseError, ReleaseFolder};
use letter_updates::{TrustedKeys, UpdateError, Version};
use tempfile::TempDir;

const PASSWORD: &str = "invented for this test";

fn password() -> Option<String> {
    Some(PASSWORD.to_owned())
}

#[test]
fn a_release_is_signed_checked_and_renewed() {
    let home = TempDir::new().expect("a folder");
    let key = KeyFile::at(&home.path().join("release.key")).expect("a place");
    let public = key.create(password()).expect("a key");
    assert!(matches!(
        key.create(password()),
        Err(ReleaseError::KeyExists(_))
    ));
    let wrong = key.unlock(Some("another".to_owned()));
    assert!(matches!(wrong, Err(ReleaseError::Key(_))));

    let files = home.path().join("upload");
    fs::create_dir(&files).expect("a folder");
    let windows = files.join("letter-1.2.0-windows-x86_64.zip");
    fs::write(&windows, "for Windows").expect("a file");
    fs::write(files.join("letter-1.2.0-linux-aarch64.tar.gz"), "for Linux").expect("a file");
    fs::write(files.join("letter-1.1.0-linux-x86_64.tar.gz"), "old").expect("a file");

    let start: DateTime<Utc> = "2027-03-01T09:00:00Z".parse().expect("a time");
    let release = |version: &str| NewRelease {
        version: Version::parse(version).expect("a version"),
        notes: BTreeMap::from([("en".to_owned(), "Finds more.".to_owned())]),
        published: start,
        lifetime: TimeDelta::days(90),
    };
    let folder = ReleaseFolder::new(&files);
    let signer = key.unlock(password()).expect("the key");
    let none = folder.describe(release("3.0.0"), &signer);
    assert!(matches!(none, Err(ReleaseError::NoFiles { .. })));
    let checked = folder.describe(release("1.2.0"), &signer).expect("signed");
    assert_eq!(
        checked.files,
        [
            "letter-1.2.0-linux-aarch64.tar.gz",
            "letter-1.2.0-windows-x86_64.zip"
        ]
    );

    let keys = TrustedKeys::parse(&public).expect("the public key");
    let later = start + TimeDelta::days(90);
    let expired = folder.check(&keys, later).expect_err("too late");
    assert!(matches!(
        expired,
        ReleaseError::Description(UpdateError::Expired { .. })
    ));
    folder
        .renew(later, TimeDelta::days(30), &signer)
        .expect("renewed");
    assert_eq!(folder.check(&keys, later).expect("valid"), checked);

    fs::write(&windows, "for Winters").expect("a change");
    let changed = folder.check(&keys, later).expect_err("changed");
    assert!(matches!(
        changed,
        ReleaseError::Description(UpdateError::Changed { .. })
    ));
}

#[test]
fn a_private_key_stays_out_of_the_repository() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let key = KeyFile::at(&here.join("release.key"));
    assert!(matches!(key, Err(ReleaseError::KeyInRepository { .. })));
}
