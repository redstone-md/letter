//! The files behind the server, changed as by a delivery, another program or a
//! fault.

use std::{
    fs,
    io::{BufWriter, Write},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    time::Duration,
};

use super::{Dovecot, USER, dovecot::INBOX_FILE};

impl Dovecot {
    /// Delivers a message the way a mail server would: into the maildir.
    pub fn deliver(&self, name: &str, raw: &str) {
        self.deliver_to("", name, raw);
    }

    /// Delivers into a folder such as `.Junk`.
    pub fn deliver_to(&self, folder: &str, name: &str, raw: &str) {
        let file = self.mail().join(folder).join("new").join(name);
        fs::write(&file, raw.replace('\n', "\r\n")).expect("the message");
        allow_all(&file);
    }

    /// Files a message with flags in the letters of a maildir: `S` for seen,
    /// `F` for a star, `T` for one that a program has marked as deleted.
    pub fn file(&self, name: &str, flags: &str, raw: &str) -> PathBuf {
        self.file_in("", name, flags, raw)
    }

    fn file_in(&self, folder: &str, name: &str, flags: &str, raw: &str) -> PathBuf {
        let folder = self.mail().join(folder).join("cur");
        let file = folder.join(format!("{name}:2,{flags}"));
        fs::write(&file, raw).expect("the message");
        allow_all(&file);
        file
    }

    /// Files a message that was read long ago.
    pub fn file_old(&self, folder: &str, name: &str, raw: &str) {
        let file = self.file_in(folder, name, "S", raw);
        let past = std::time::SystemTime::now() - Duration::from_secs(200 * 24 * 3600);
        fs::File::options()
            .append(true)
            .open(&file)
            .and_then(|file| file.set_modified(past))
            .expect("a date");
    }

    /// Takes from the server the right to read a message that it lists, or
    /// gives it back.
    pub fn set_readable(&self, name: &str, is_readable: bool) {
        let mode = if is_readable { 0o777 } else { 0 };
        for file in self.files_of(name) {
            fs::set_permissions(file, fs::Permissions::from_mode(mode)).expect("permissions");
        }
    }

    /// Deletes a message of the inbox.
    pub fn delete(&self, name: &str) {
        for file in self.files_of(name) {
            fs::remove_file(file).expect("a deletion");
        }
    }

    /// The server adds to the name when it has seen a message.
    fn files_of(&self, name: &str) -> Vec<PathBuf> {
        ["new", "cur"]
            .into_iter()
            .flat_map(|part| fs::read_dir(self.mail().join(part)).expect("a folder"))
            .map(|file| file.expect("a file").path())
            .filter(|path| {
                let file = path.file_name().unwrap_or_default();
                file.to_string_lossy().starts_with(name)
            })
            .collect()
    }

    /// Moves a message of the inbox to a folder that was not there before, as a
    /// rule on the server would.
    pub fn move_to_new_folder(&self, name: &str, folder: &str) {
        let folder = self.mail().join(format!(".{folder}"));
        fs::create_dir(&folder).expect("a folder");
        allow_all(&folder);
        for part in ["cur", "new", "tmp"] {
            fs::create_dir(folder.join(part)).expect("a folder");
            allow_all(&folder.join(part));
        }
        for file in self.files_of(name) {
            fs::rename(file, folder.join("new").join(name)).expect("a move");
        }
    }

    /// Makes a folder that the server lists and cannot open.
    pub fn add_closed_folder(&self, name: &str) {
        let folder = self.mail().join(format!(".{name}"));
        fs::create_dir(&folder).expect("a folder");
        fs::write(folder.join("maildirfolder"), "").expect("a marker");
        for part in ["cur", "new", "tmp"] {
            fs::create_dir(folder.join(part)).expect("a folder");
            fs::set_permissions(folder.join(part), fs::Permissions::from_mode(0o700))
                .expect("permissions");
        }
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).expect("permissions");
    }

    /// Writes the whole inbox of a `MailLayout::Mbox` server.
    pub fn fill_inbox(&self, messages: impl Iterator<Item = String>) {
        fs::create_dir_all(self.mail()).expect("a mail directory");
        allow_all(&self.mail());
        let file = self.mail().join(INBOX_FILE);
        let mut inbox = BufWriter::new(fs::File::create(&file).expect("the inbox"));
        for message in messages {
            inbox.write_all(message.as_bytes()).expect("a message");
        }
        inbox.flush().expect("the inbox");
        allow_all(&file);
    }

    /// Deletes every message of the inbox, as a provider or another program
    /// would.
    pub fn empty_inbox(&self) {
        self.empty_folder("");
    }

    /// The same for a folder such as `.Drafts`.
    pub fn empty_folder(&self, folder: &str) {
        for part in ["cur", "new"] {
            for file in fs::read_dir(self.mail().join(folder).join(part)).expect("a folder") {
                fs::remove_file(file.expect("a file").path()).expect("a deletion");
            }
        }
    }

    /// Takes every message out of a folder and puts it back, which gives it a new
    /// number.
    pub fn deliver_again(&self, folder: &str) {
        let folder = self.mail().join(folder);
        for file in fs::read_dir(folder.join("cur")).expect("a folder") {
            let old = file.expect("a file");
            let name = old.file_name().to_string_lossy().into_owned();
            let name = name.split([',', ':']).next().unwrap_or_default();
            let new = folder.join("new").join(format!("9{name}"));
            fs::rename(old.path(), new).expect("a move");
        }
    }

    /// The sources in a folder such as `.Sent`; an empty name is the inbox.
    pub fn sources(&self, folder: &str) -> Vec<String> {
        ["new", "cur"]
            .into_iter()
            .flat_map(|part| fs::read_dir(self.mail().join(folder).join(part)).expect("a folder"))
            .map(|file| fs::read_to_string(file.expect("a file").path()).expect("text"))
            .collect()
    }

    /// Loses the numbering of the inbox, as after a repair of the server. The
    /// next message gets the UID of an earlier one.
    pub fn lose_numbers(&self) {
        for file in fs::read_dir(self.mail()).expect("a folder").flatten() {
            if file.file_name().to_string_lossy().starts_with("dovecot") {
                fs::remove_file(file.path()).expect("a deletion");
            }
        }
    }

    fn mail(&self) -> PathBuf {
        self.home.path().join("mail").join(USER)
    }
}

/// Dovecot runs as another user than the test.
fn allow_all(path: &Path) {
    fs::set_permissions(path, fs::Permissions::from_mode(0o777)).expect("permissions");
}
