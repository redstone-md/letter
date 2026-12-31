//! From a new key to a release that Letter accepts.

use std::{fs, path::Path};

use letter_release::{KeyFile, ReleaseError, ReleaseFolder};
use letter_updates::{Checksum, TrustedKeys, UpdateError};
use tempfile::TempDir;

const PASSWORD: &str = "invented for this test";

fn password() -> Option<String> {
    Some(PASSWORD.to_owned())
}

#[test]
fn a_release_is_signed_and_checked() {
    let home = TempDir::new().expect("a folder");
    let key = KeyFile::at(&home.path().join("release.key")).expect("a place");
    let public = key.create(password()).expect("a key");
    assert!(matches!(
        key.create(password()),
        Err(ReleaseError::KeyExists(_))
    ));
    let wrong = key.unlock(Some("another".to_owned()));
    assert!(matches!(wrong, Err(ReleaseError::Key(_))));

    let files = home.path().join("release");
    fs::create_dir(&files).expect("a folder");
    let name = "letter-1.2.0-windows-x64.zip";
    let write = |name: &str, content: &str| fs::write(files.join(name), content).expect("a file");
    write(name, "for Windows");
    write("SHA256SUMS", "");
    let folder = ReleaseFolder::new(&files);
    let signer = key.unlock(password()).expect("the key");
    assert!(matches!(
        folder.sign(&signer),
        Err(ReleaseError::NoFiles(_))
    ));
    let (sum, _) = Checksum::of("for Windows".as_bytes()).expect("a checksum");
    write("SHA256SUMS", &format!("{sum}  {name}\n"));
    assert_eq!(folder.sign(&signer).expect("signed"), [name]);

    let keys = TrustedKeys::parse(&public).expect("the public key");
    assert_eq!(folder.check(&keys).expect("valid"), [name]);
    write(name, "for Winters");
    for changed in [folder.check(&keys), folder.sign(&signer)] {
        assert!(matches!(
            changed,
            Err(ReleaseError::Release(UpdateError::Changed { .. }))
        ));
    }
}

#[test]
fn a_private_key_stays_out_of_the_repository() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let key = KeyFile::at(&here.join("release.key"));
    assert!(matches!(key, Err(ReleaseError::KeyInRepository { .. })));
}
