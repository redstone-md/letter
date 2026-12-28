//! Real servers for tests: Dovecot for IMAP, a minimal SMTP sink for sending.

use std::{
    fs,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU16, Ordering},
    time::Duration,
};

use tempfile::TempDir;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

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
            let (status, body) = if is_known {
                ("200 OK", r#"{"email":"mira@letter.test"}"#)
            } else {
                ("401 Unauthorized", "{}")
            };
            let length = body.len();
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
            )
            .ok();
        }
    });
    port
}

pub struct Dovecot {
    process: Child,
    home: TempDir,
    pub port: u16,
}

impl Dovecot {
    /// Runs in the foreground from its own directory, so it needs no setup
    /// and does not touch a Dovecot installed on the system.
    pub fn start() -> Self {
        let home = tempfile::tempdir().expect("a temporary directory");
        // Dovecot drops privileges, and must still reach its files.
        fs::set_permissions(home.path(), fs::Permissions::from_mode(0o755)).expect("permissions");
        let mail = home.path().join("mail");
        fs::create_dir(&mail).expect("a mail directory");
        fs::set_permissions(&mail, fs::Permissions::from_mode(0o777)).expect("permissions");
        let port = free_port();
        let config = home.path().join("dovecot.conf");
        fs::write(&config, Self::config(home.path(), port)).expect("the configuration");
        let introspection = format!(
            "introspection_mode = auth\nintrospection_url = http://127.0.0.1:{}/\n\
             username_attribute = email\n",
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

    fn config(home: &Path, port: u16) -> String {
        let home = home.display();
        format!(
            r#"
protocols = imap
listen = 127.0.0.1
ssl = no
disable_plaintext_auth = no
base_dir = {home}/run
state_dir = {home}/state
log_path = {home}/dovecot.log
mail_location = maildir:{home}/mail/%u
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
    pub fn deliver(&self, user: &str, name: &str, raw: &str) {
        let maildir = self.home.path().join("mail").join(user).join("new");
        let file = maildir.join(name);
        fs::write(&file, raw.replace('\n', "\r\n")).expect("the message");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o666)).expect("permissions");
    }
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

/// Accepts one message and returns its raw text.
pub async fn receive_one_message(listener: tokio::net::TcpListener) -> std::io::Result<String> {
    let (stream, _) = listener.accept().await?;
    let (reader, mut writer) = stream.into_split();
    let mut lines = BufReader::new(reader).lines();
    writer.write_all(b"220 test\r\n").await?;
    let mut message = None;
    while let Some(line) = lines.next_line().await? {
        let reply: &[u8] = match line.split(' ').next().unwrap_or_default() {
            "EHLO" => b"250-test\r\n250 AUTH PLAIN LOGIN\r\n",
            "AUTH" => b"235 ok\r\n",
            "DATA" => {
                writer.write_all(b"354 go\r\n").await?;
                let mut text = String::new();
                while let Some(line) = lines.next_line().await?.filter(|line| line != ".") {
                    text.push_str(&line);
                    text.push('\n');
                }
                message = Some(text);
                b"250 ok\r\n"
            }
            "QUIT" => {
                writer.write_all(b"221 bye\r\n").await?;
                break;
            }
            _ => b"250 ok\r\n",
        };
        writer.write_all(reply).await?;
        if message.is_some() {
            break;
        }
    }
    Ok(message.unwrap_or_default())
}
