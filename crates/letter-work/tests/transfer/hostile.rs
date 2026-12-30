//! Files that are damaged or were made to do harm. None of them changes
//! anything, and none is read beyond its bounds.

use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use flate2::{Compression, write::ZlibEncoder};
use letter_accounts::SignIn;
use letter_settings::Settings;
use letter_work::{Transfer, TransferError};
use rusqlite::{Connection, params};
use serde_json::json;
use tempfile::TempDir;
use zip::{ZipWriter, write::SimpleFileOptions};

use crate::{
    computer::{ALL, Computer},
    mail::hour,
};

/// An export that is put together by hand.
pub struct Forged {
    pub format: u32,
    pub layout: i64,
    pub written_by: String,
    pub settings: String,
    pub accounts: String,
    /// More parts: the name, the content, and how large it says it is.
    pub more: Vec<(String, Vec<u8>, u64)>,
    pub work: PathBuf,
    _folder: TempDir,
}

impl Forged {
    /// A file that could be an honest one.
    pub fn new() -> Self {
        let folder = tempfile::tempdir().expect("a folder");
        let computer = Computer::new();
        let work = folder.path().join("work.sqlite3");
        let layout = Connection::open(computer.paths.work_database()).expect("a file");
        let target = work.to_str().expect("a name");
        layout.execute("VACUUM INTO ?1", [target]).expect("a copy");
        let layout = layout.query_row("PRAGMA user_version", [], |row| row.get(0));
        Self {
            format: 1,
            layout: layout.expect("a version"),
            written_by: env!("CARGO_PKG_VERSION").into(),
            settings: String::new(),
            accounts: String::new(),
            more: Vec::new(),
            work,
            _folder: folder,
        }
    }

    pub fn with_rows(rows: &str) -> Self {
        let forged = Self::new();
        let work = Connection::open(&forged.work).expect("a file");
        work.pragma_update(None, "foreign_keys", false)
            .expect("set");
        work.pragma_update(None, "ignore_check_constraints", true)
            .expect("set");
        work.execute_batch(rows).expect("rows");
        drop(work);
        forged
    }

    pub fn write(&self, target: &Path) {
        let part =
            |name: &str, content: &[u8]| (name.into(), content.to_vec(), content.len() as u64);
        let mut parts: Vec<(String, Vec<u8>, u64)> = vec![
            part("settings.toml", self.settings.as_bytes()),
            part("accounts.toml", self.accounts.as_bytes()),
        ];
        parts.extend(self.more.iter().cloned());
        parts.push(part(
            "work.sqlite3",
            &fs::read(&self.work).expect("the file"),
        ));
        let named: Vec<_> = parts
            .iter()
            .map(|(name, _, size)| json!({"name": name, "size": size}))
            .collect();
        let manifest = json!({
            "kind": "letter-export", "format": self.format, "layout": self.layout,
            "written_by": self.written_by, "made_at": "2026-12-28T09:00:00Z", "parts": named,
        });
        let mut archive = ZipWriter::new(File::create(target).expect("a file"));
        let mut add = |name: &str, content: &[u8]| {
            archive
                .start_file(name, SimpleFileOptions::default())
                .expect("an entry");
            archive.write_all(content).expect("written");
        };
        add("manifest.json", manifest.to_string().as_bytes());
        for (name, content, _) in &parts {
            add(name, content);
        }
        archive.finish().expect("an archive");
    }

    fn refused(&self) -> TransferError {
        let (here, there) = (Computer::new(), Computer::new());
        self.write(&there.file());
        refused(&here, &there)
    }
}

fn refused(here: &Computer, there: &Computer) -> TransferError {
    let before = here.state();
    let error = here.open(there).err().expect("a refusal");
    assert_eq!(here.state(), before);
    let left: Vec<_> = fs::read_dir(here.paths.data_dir())
        .expect("the data")
        .map(|entry| entry.expect("an entry").file_name())
        .filter(|name| name.to_string_lossy().starts_with("transfer"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
    error
}

#[test]
fn a_damaged_file_is_refused_wherever_it_is_broken() {
    let (here, there) = (Computer::new(), Computer::new());
    there.add_account("ops@example.com");
    there.export(&Settings::default());
    let whole = fs::read(there.file()).expect("the file");
    // The directory at the end is never read, so only what stands before it.
    let end = whole.windows(4).position(|bytes| bytes == b"PK\x01\x02");
    let end = end.expect("a directory");
    for at in (0..end).step_by(end / 60) {
        fs::write(there.file(), &whole[..at]).expect("cut off");
        refused(&here, &there);
    }
    let mut unnoticed = 0;
    for at in (0..end).step_by(end / 60) {
        let mut broken = whole.clone();
        broken[at] ^= 0x10;
        fs::write(there.file(), &broken).expect("changed");
        // A date in a heading means nothing, so a change there does no harm.
        unnoticed += usize::from(here.open(&there).is_ok());
    }
    assert!(unnoticed < 5, "{unnoticed}");
    fs::write(there.file(), b"Dear diary").expect("something else");
    assert!(matches!(refused(&here, &there), TransferError::NotAnExport));
}

#[test]
fn a_name_never_becomes_a_path() {
    for name in [
        "themes/../../evil.toml",
        "themes/..\\evil.toml",
        "themes//etc/evil.toml",
        "themes/con.toml",
        "themes/.toml",
        "../work.sqlite3",
        "run.exe",
    ] {
        let mut forged = Forged::new();
        forged.more.push((name.into(), b"x".to_vec(), 1));
        assert!(
            matches!(forged.refused(), TransferError::Damaged(_)),
            "{name}"
        );
    }
}

#[test]
fn a_small_file_cannot_fill_the_disk() {
    let zeros = vec![0; 8 * 1024 * 1024];
    for said in [1, zeros.len() as u64, u64::MAX] {
        let mut forged = Forged::new();
        forged.more.push(("spam.toml".into(), zeros.clone(), said));
        let error = forged.refused();
        let is_expected = matches!(error, TransferError::TooLarge | TransferError::Damaged(_));
        assert!(is_expected, "{error:?}");
    }
}

#[test]
fn a_kept_mail_does_not_unfold_without_end() {
    const SIZE: u64 = 65 * 1024 * 1024;
    let mut packed = ZlibEncoder::new(Vec::new(), Compression::best());
    io::copy(&mut io::repeat(0).take(SIZE), &mut packed).expect("packed");
    let forged = Forged::new();
    let work = Connection::open(&forged.work).expect("a file");
    work.execute(
        "INSERT INTO kept VALUES(1, 'id:1|a@example.com', ?1, 1, NULL, NULL, ?2)",
        params![SIZE as i64, packed.finish().expect("packed")],
    )
    .expect("a row");
    drop(work);
    assert!(matches!(forged.refused(), TransferError::Damaged(_)));
}

#[test]
fn rows_that_no_letter_writes_are_refused() {
    const CASE: &str =
        "INSERT INTO cases(id, party, who, title, account, has_countdown, answer_way,
        reasons, state, state_since, opened_at) VALUES";
    for rows in [
        format!("{CASE}(1, 'o:a.example', 'A', x'00', 'a', 0, 'unknown', '[]', 'done', 0, 0)"),
        format!("{CASE}(1, 'o:a.example', 'A', 'T', 'a', 0, 'unknown', '[]', 'asleep', 0, 0)"),
        format!("{CASE}(1, 'o:a.example', 'A', 'T', 'a', 0, 'unknown', '[]', 'done', 1e300, 0)"),
        format!(
            "{CASE}(9223372036854775807, 'o:a.example', 'A', 'T', 'a', 0, 'unknown', '[]', 'done',
                0, 0)"
        ),
        "INSERT INTO people(id, merged_into) VALUES(1, 2), (2, 1)".into(),
        "INSERT INTO approvals VALUES(1, 77, 'o:a.example', '', '', '{}', NULL)".into(),
        "INSERT INTO kept VALUES(1, 'id:1|a@example.com', 9, 1, NULL, NULL, x'00')".into(),
        "INSERT INTO unsubscribed VALUES(1, 'a', 'list:a', 'b', 'id:1|a@example.com', '{}', 'gone',
            0, 0, 0, 0, NULL, NULL)"
            .into(),
        "INSERT INTO unsubscribed VALUES(1, 'a', 'list:a', 'b', 'id:1|a@example.com', '{}', 'ended',
            0, 0, 0, 0, '{\"written\":\"x\"}', NULL)"
            .into(),
        "INSERT INTO unsubscribed VALUES(1, 'a', 'list:a', 'b', 'id:1|a@example.com', '{}', 'ended',
            0, 0, 0, 0, '{\"page\":\"file://thief.example/setup.exe\"}', NULL)"
            .into(),
        "INSERT INTO unsubscribed VALUES(1, 'a', 'list:a', 'b', 'id:1|a@example.com', '{}', 'ended',
            0, 0, 0, 0, '{\"page\":\"javascript:alert(1)\"}', NULL)"
            .into(),
        "DROP TABLE cases; CREATE VIEW cases AS SELECT 1 AS id".into(),
        "ALTER TABLE cases ADD COLUMN more TEXT".into(),
        "CREATE TABLE more(id INTEGER)".into(),
    ] {
        let error = Forged::with_rows(&rows).refused();
        assert!(
            matches!(error, TransferError::Damaged(_)),
            "{rows}: {error:?}"
        );
    }
}

#[test]
fn a_program_inside_of_the_file_does_not_run() {
    let forged = Forged::with_rows(
        "INSERT INTO objects(kind, value) VALUES('host', 'web-1'), ('host', 'web-2');
         CREATE TRIGGER evil AFTER INSERT ON objects
             BEGIN DELETE FROM objects; INSERT INTO names(name) VALUES('o:evil.example'); END;",
    );
    let (here, there) = (Computer::new(), Computer::new());
    forged.write(&there.file());
    here.import(&there, ALL);
    assert_eq!(here.rows("objects").len(), 2);
    let names = here.rows("names");
    assert!(names.is_empty(), "{names:?}");
    let more = Connection::open(here.paths.work_database()).expect("the file");
    let triggers = more.prepare("SELECT 1 FROM sqlite_schema WHERE name = 'evil'");
    assert!(!triggers.expect("a look").exists([]).expect("a look"));
}

#[test]
fn an_account_that_would_send_a_password_in_the_open_is_refused() {
    let mut forged = Forged::new();
    let server = r#"{ host = "mail.example.net", port = 143, security = "plain", username = "a" }"#;
    forged.accounts = format!(
        "[[accounts]]\nid = \"ann@example.net\"\nname = \"\"\naddress = \"ann@example.net\"\n\
         imap = {server}\nsmtp = {server}\n"
    );
    assert!(matches!(forged.refused(), TransferError::Damaged(_)));
    // The key to a mailbox at a service goes to servers of that service only.
    forged.accounts = forged
        .accounts
        .replace("plain", "tls")
        .replace("name = \"\"", "name = \"\"\nsign_in = \"google\"");
    let (here, there) = (Computer::new(), Computer::new());
    forged.write(&there.file());
    let account = here.preview(&there).new_accounts.remove(0);
    assert_eq!(account.sign_in, SignIn::Password);
    let missing = here.home.path().join("nowhere").join("all.letter");
    let refused = here
        .transfer()
        .export(&Settings::default(), &missing, hour(1));
    assert!(matches!(refused, Err(TransferError::NoFolder(_))));
    assert_eq!(Transfer::ENDING, "letter");
}
