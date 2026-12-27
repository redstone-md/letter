//! Real servers for tests: Dovecot for IMAP, a minimal SMTP sink for sending.

use std::{
    fs,
    net::{TcpListener, TcpStream},
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};

use tempfile::TempDir;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

pub const PASSWORD: &str = "letter-test";

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .expect("a free port")
        .port()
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
            if TcpStream::connect(("127.0.0.1", port)).is_ok() {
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
