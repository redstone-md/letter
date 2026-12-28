//! A Dovecot that writes down every command, and everything it knows of its
//! mail.

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    process::Command,
    sync::atomic::{AtomicU32, Ordering},
};

use chrono::{DateTime, Utc};

#[expect(dead_code, reason = "the tests of letter-mail use the rest")]
#[path = "../../../../../letter-mail/tests/support/dovecot.rs"]
mod dovecot;

pub use dovecot::PASSWORD;
use dovecot::{Dovecot, MailLayout};

pub const USER: &str = "mira@letter.test";

const FOLDERS: [&str; 5] = ["INBOX", "Sent", "Junk", "Trash", "Projects"];
/// Commands that change nothing on a server.
const READING: [&str; 11] = [
    "CAPABILITY",
    "NOOP",
    "LIST",
    "STATUS",
    "EXAMINE",
    "SEARCH",
    "FETCH",
    "IDLE",
    "DONE",
    "LOGOUT",
    "ID",
];

/// The number is that of the next message.
pub struct Recorded(Dovecot, AtomicU32);

impl Recorded {
    pub fn start() -> Self {
        let settings = "protocol imap {\n  rawlog_dir = %h/../../rawlog\n}\n";
        let server = Self(
            Dovecot::with(MailLayout::Maildir, settings),
            AtomicU32::new(0),
        );
        let log = server.0.home.path().join("rawlog");
        fs::create_dir(&log).expect("a folder for the commands");
        fs::set_permissions(&log, fs::Permissions::from_mode(0o777)).expect("permissions");
        server
    }

    pub fn port(&self) -> u16 {
        self.0.port
    }

    /// Files a message as a delivery at that time would.
    pub fn deliver(&self, folder: &str, at: DateTime<Utc>, raw: &str) {
        let mail = self.0.home.path().join("mail").join(USER);
        let folder = match folder {
            "INBOX" => mail.clone(),
            other => mail.join(format!(".{other}")),
        };
        for part in ["cur", "new", "tmp"] {
            fs::create_dir_all(folder.join(part)).expect("a folder");
        }
        let number = self.1.fetch_add(1, Ordering::Relaxed);
        let name = format!("{}.M{number}.letter", at.timestamp());
        let path = folder.join("new").join(name);
        fs::write(&path, raw).expect("a message");
        let file = fs::File::options().append(true).open(&path);
        file.and_then(|file| file.set_modified(at.into()))
            .expect("a date");
        let owned = Command::new("chown")
            .args(["-R", "mail:mail"])
            .arg(&mail)
            .status();
        assert!(owned.is_ok_and(|status| status.success()));
    }

    /// Marks the message with this subject, as another program would.
    pub fn mark(&self, subject: &str, flag: &str) {
        let query = ["mailbox", "INBOX", "subject", subject];
        self.admin(&[&["flags", "add", "-u", USER, flag][..], &query].concat());
    }

    /// Folders with their counts and numbering, and every message with its
    /// flags, dates and number of changes.
    pub fn state(&self) -> String {
        let counts = "messages recent uidnext uidvalidity unseen highestmodseq vsize guid";
        // First, because Dovecot creates its own folders when one is opened.
        let mut state = String::new();
        for folder in FOLDERS {
            let facts = "uid guid flags modseq date.received date.saved size.physical hdr";
            state += &self.admin(&["fetch", "-u", USER, facts, "mailbox", folder, "all"]);
        }
        let mut folders = Vec::new();
        for question in [
            &["mailbox", "list", "-u", USER][..],
            &["mailbox", "list", "-s", "-u", USER],
            &["mailbox", "status", "-u", USER, counts, "*"],
        ] {
            let answer = self.admin(question);
            folders.extend(answer.lines().map(str::to_owned));
        }
        // Dovecot lists folders in any order.
        folders.sort();
        state += &folders.join("\n");
        assert!(state.contains("\\Flagged") && state.contains("highestmodseq"));
        state
    }

    /// Looks at every command that any connection has sent.
    pub fn assert_only_read(&self) {
        let mut opened = 0;
        for file in fs::read_dir(self.0.home.path().join("rawlog")).expect("the commands") {
            let path = file.expect("a file").path();
            if path.extension().is_none_or(|ending| ending != "in") {
                continue;
            }
            for line in fs::read_to_string(&path).expect("commands").lines() {
                let verb = verb(line);
                assert!(READING.contains(&verb), "{line}");
                let bodies = line.matches("BODY[").count() + line.matches("RFC822 ").count();
                assert_eq!(bodies, 0, "it would mark mail as read: {line}");
                opened += usize::from(verb == "EXAMINE");
            }
        }
        assert!(opened > 0, "nothing was recorded");
    }

    fn admin(&self, arguments: &[&str]) -> String {
        let output = Command::new("doveadm")
            .arg("-c")
            .arg(self.0.home.path().join("dovecot.conf"))
            .args(arguments)
            .output()
            .expect("doveadm is installed");
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "doveadm {arguments:?}: {errors}");
        String::from_utf8_lossy(&output.stdout).into_owned()
    }
}

/// `1735380000.123 A0007 UID FETCH 4 (FLAGS)` is a `FETCH`.
fn verb(line: &str) -> &str {
    let is_time = |word: &str| word.parse::<f64>().is_ok();
    let mut words = line.split_whitespace().skip_while(|word| is_time(word));
    match (words.next(), words.next()) {
        (Some("DONE"), None) => "DONE",
        (_, Some("UID")) => words.next().unwrap_or_default(),
        (_, verb) => verb.unwrap_or_default(),
    }
}
