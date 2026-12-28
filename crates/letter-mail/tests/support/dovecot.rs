use std::{
    fs,
    io::{BufWriter, Read, Write},
    net::{TcpListener, TcpStream},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU16, Ordering},
    time::Duration,
};

use tempfile::TempDir;

use super::USER;

pub const PASSWORD: &str = "letter-test";
pub const TOKEN: &str = "letter-token";

/// Ports below the range that the system hands out on its own. A port from that
/// range could be taken again before Dovecot binds it.
fn free_port() -> u16 {
    static NEXT: AtomicU16 = AtomicU16::new(0);
    let start = 10_000 + (std::process::id() % 1000) as u16 * 20;
    loop {
        let port = start + NEXT.fetch_add(1, Ordering::Relaxed);
        if TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return port;
        }
    }
}

/// Whether an IMAP server greets on this port.
fn greets(port: u16) -> bool {
    let mut greeting = [0; 4];
    TcpStream::connect(("127.0.0.1", port))
        .and_then(|mut stream| stream.read_exact(&mut greeting))
        .is_ok_and(|()| &greeting == b"* OK")
}

/// Tells Dovecot whose token it was shown.
fn introspection_server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
    let port = listener.local_addr().expect("an address").port();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut request = [0; 4096];
            let read = stream.read(&mut request).unwrap_or_default();
            let is_known =
                String::from_utf8_lossy(&request[..read]).contains(&format!("Bearer {TOKEN}\r\n"));
            let body = if is_known {
                r#"{"active":true,"email":"mira@letter.test"}"#
            } else {
                r#"{"active":false}"#
            };
            let length = body.len();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
            )
            .ok();
        }
    });
    port
}

/// How the server keeps its mail.
#[derive(Clone, Copy)]
pub enum MailLayout {
    /// One file per message.
    Maildir,
    /// One file per folder, for very many messages.
    Mbox,
}

const INBOX_FILE: &str = "inbox";

pub struct Dovecot {
    process: Child,
    home: TempDir,
    pub port: u16,
}

impl Dovecot {
    /// Runs in the foreground from its own directory, so it needs no setup
    /// and does not touch a Dovecot installed on the system.
    pub fn start() -> Self {
        Self::with(MailLayout::Maildir, "")
    }

    /// Starts with another way of keeping mail and more lines of settings.
    pub fn with(layout: MailLayout, settings: &str) -> Self {
        let home = tempfile::tempdir().expect("a temporary directory");
        // Dovecot drops privileges, and must still reach its files.
        fs::set_permissions(home.path(), fs::Permissions::from_mode(0o755)).expect("permissions");
        let mail = home.path().join("mail");
        fs::create_dir(&mail).expect("a mail directory");
        fs::set_permissions(&mail, fs::Permissions::from_mode(0o777)).expect("permissions");
        let port = free_port();
        let config = home.path().join("dovecot.conf");
        fs::write(&config, Self::config(home.path(), port, layout) + settings)
            .expect("the configuration");
        let introspection = format!(
            "introspection_mode = auth\nintrospection_url = http://127.0.0.1:{}/\n\
             username_attribute = email\nactive_attribute = active\nactive_value = true\n",
            introspection_server()
        );
        fs::write(home.path().join("oauth2.conf"), introspection).expect("the configuration");
        let process = Command::new("dovecot")
            .arg("-F")
            .arg("-c")
            .arg(&config)
            .stderr(Stdio::inherit())
            .spawn()
            .expect("dovecot is installed");
        let server = Self {
            process,
            home,
            port,
        };
        for _ in 0..100 {
            if greets(port) {
                return server;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("dovecot did not start");
    }

    fn config(home: &Path, port: u16, layout: MailLayout) -> String {
        let home = home.display();
        let location = match layout {
            MailLayout::Maildir => format!("maildir:{home}/mail/%u"),
            MailLayout::Mbox => format!("mbox:{home}/mail/%u:INBOX={home}/mail/%u/{INBOX_FILE}"),
        };
        format!(
            r#"
protocols = imap
listen = 127.0.0.1
ssl = no
disable_plaintext_auth = no
auth_failure_delay = 0
base_dir = {home}/run
state_dir = {home}/state
log_path = {home}/dovecot.log
mail_location = {location}
first_valid_uid = 1
auth_mechanisms = plain login xoauth2
passdb {{
  driver = oauth2
  mechanisms = xoauth2
  args = {home}/oauth2.conf
}}
passdb {{
  driver = static
  args = password={PASSWORD}
}}
userdb {{
  driver = static
  args = uid=mail gid=mail home={home}/mail/%u
}}
service imap-login {{
  inet_listener imap {{
    port = {port}
  }}
  inet_listener imaps {{
    port = 0
  }}
}}
namespace inbox {{
  inbox = yes
  mailbox Trash {{
    auto = create
    special_use = \Trash
  }}
  mailbox Sent {{
    auto = create
    special_use = \Sent
  }}
  mailbox Junk {{
    auto = create
    special_use = \Junk
  }}
}}
"#
        )
    }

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

    /// Files a message that was read long ago.
    pub fn file_old(&self, folder: &str, name: &str, raw: &str) {
        let file = self
            .mail()
            .join(folder)
            .join("cur")
            .join(format!("{name}:2,S"));
        fs::write(&file, raw).expect("the message");
        let past = std::time::SystemTime::now() - Duration::from_secs(200 * 24 * 3600);
        fs::File::options()
            .append(true)
            .open(&file)
            .and_then(|file| file.set_modified(past))
            .expect("a date");
        allow_all(&file);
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
        for part in ["cur", "new"] {
            for file in fs::read_dir(self.mail().join(part)).expect("a folder") {
                fs::remove_file(file.expect("a file").path()).expect("a deletion");
            }
        }
    }

    /// Gives the inbox a new UIDVALIDITY. Numbers and counts stay the same,
    /// which makes it the easiest change to overlook.
    pub fn renew_inbox(&self) {
        let is_done = Command::new("doveadm")
            .arg("-c")
            .arg(self.home.path().join("dovecot.conf"))
            .args(["mailbox", "update", "-u", USER])
            .args(["--uid-validity", "4000000000", "INBOX"])
            .status()
            .is_ok_and(|status| status.success());
        assert!(is_done, "doveadm failed");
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

impl Drop for Dovecot {
    fn drop(&mut self) {
        // Dovecot stops its helpers on SIGTERM, but not when killed.
        let stopped = Command::new("kill")
            .arg(self.process.id().to_string())
            .status();
        if stopped.is_ok() {
            self.process.wait().ok();
        }
    }
}
