use std::io;

/// Repeats what Windows refuses while somebody else, often a virus scanner, has
/// the file open. It takes a second at most. Other systems never refuse that,
/// and every other error is told at once.
pub fn past_readers<T>(mut act: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    #[cfg(windows)]
    for _ in 0..50 {
        match act() {
            Err(error) if is_busy(&error) => {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            done => return done,
        }
    }
    act()
}

#[cfg(windows)]
fn is_busy(error: &io::Error) -> bool {
    const ACCESS_DENIED: i32 = 5;
    const SHARING_VIOLATION: i32 = 32;
    const LOCK_VIOLATION: i32 = 33;
    matches!(
        error.raw_os_error(),
        Some(ACCESS_DENIED | SHARING_VIOLATION | LOCK_VIOLATION)
    )
}

#[cfg(all(test, windows))]
mod tests {
    use std::{
        fs::{self, File},
        os::windows::fs::OpenOptionsExt,
        thread,
        time::Duration,
    };

    use crate::toml_file::TomlFile;

    #[test]
    fn a_document_is_saved_although_somebody_reads_it() {
        let folder = tempfile::tempdir().expect("a folder");
        let path = folder.path().join("settings.toml");
        fs::write(&path, "a = \"old\"\n").expect("written");
        let reader = File::options().read(true).share_mode(1).open(&path);
        let reader = reader.expect("open");
        let reading = thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            drop(reader);
        });
        let file = TomlFile::<toml::Table>::new(&path);
        let new = toml::toml! { a = "new" };
        file.save(&new).expect("saved after the reader");
        assert_eq!(file.load().expect("read"), new);
        reading.join().expect("the reader");
    }
}
