//! How a mailbox signs in for the first time, at servers that count.

use std::sync::{Arc, Mutex};

use letter_accounts::{Account, Credential, Endpoint, Security};
use letter_mail::{FirstLogin, MailError, Refused, SendResult};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
};

use crate::support::SmtpSink;

const SECRET: &str = "abcd-efgh-ijkl-mnop";

/// Knows one user and notes every name that signs in.
struct Doorkeeper {
    port: u16,
    names: Arc<Mutex<Vec<String>>>,
}

impl Doorkeeper {
    /// Hangs up in place of the first answer to a login when `breaks`.
    async fn start(user: &'static str, breaks: bool) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a listener");
        let port = listener.local_addr().expect("an address").port();
        let names = Arc::<Mutex<Vec<String>>>::default();
        let seen = names.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(Self::talk(stream, user, breaks, seen.clone()));
            }
        });
        Self { port, names }
    }

    async fn talk(
        stream: TcpStream,
        user: &str,
        breaks: bool,
        seen: Arc<Mutex<Vec<String>>>,
    ) -> std::io::Result<()> {
        let (reader, mut writer) = stream.into_split();
        let mut lines = BufReader::new(reader).lines();
        writer.write_all(b"* OK ready\r\n").await?;
        while let Some(line) = lines.next_line().await? {
            let (tag, command) = line.split_once(' ').unwrap_or((&line, ""));
            let mut answer = format!("{tag} OK done\r\n");
            if command.starts_with("LOGIN") {
                let name = command.split('"').nth(1).unwrap_or_default().to_owned();
                let is_known = name == user && command.contains(SECRET);
                seen.lock().expect("the names").push(name);
                if breaks {
                    return Ok(());
                }
                if !is_known {
                    answer = format!("{tag} NO [AUTHENTICATIONFAILED] {command} failed\r\n");
                }
            } else if command == "CAPABILITY" {
                answer = format!("* CAPABILITY IMAP4rev1\r\n{answer}");
            }
            writer.write_all(answer.as_bytes()).await?;
        }
        Ok(())
    }

    fn names(&self) -> Vec<String> {
        self.names.lock().expect("the names").clone()
    }
}

/// An iCloud mailbox whose servers are here.
fn mira(imap: &Doorkeeper, smtp: &SmtpSink) -> Account {
    let mut account = Account::from_address("Mira", "mira@icloud.com").expect("an account");
    let here = |port, server: &Endpoint| {
        Endpoint::new("127.0.0.1", port, Security::Plain, &server.username)
    };
    account.imap = here(imap.port, &account.imap);
    account.smtp = here(smtp.port, &account.smtp);
    account
}

fn password(text: &str) -> Credential {
    Credential::Password(text.to_owned().into())
}

#[tokio::test]
async fn the_name_that_worked_is_kept() {
    let smtp = SmtpSink::start().await;
    for (user, tried) in [
        ("mira", vec!["mira"]),
        ("mira@icloud.com", vec!["mira", "mira@icloud.com"]),
    ] {
        let imap = Doorkeeper::start(user, false).await;
        let account = mira(&imap, &smtp);
        let login = FirstLogin::default().run(account, &password(SECRET)).await;
        let admitted = login.expect("a mailbox");

        assert_eq!(admitted.account.imap.username, user);
        assert_eq!(admitted.account.smtp.username, "mira@icloud.com");
        assert_eq!(admitted.sending, Ok(()));
        assert_eq!(imap.names(), tried);
    }
}

#[tokio::test]
async fn a_wrong_password_is_tried_twice_and_never_repeated_in_words() {
    let smtp = SmtpSink::start().await;
    let imap = Doorkeeper::start("mira", false).await;
    let secret = password("my-own-word");
    let login = FirstLogin::default().run(mira(&imap, &smtp), &secret);

    let Err(MailError::Authentication(words)) = login.await else {
        panic!("the server refused");
    };
    assert_eq!(imap.names(), ["mira", "mira@icloud.com"]);
    assert!(words.contains("failed") && !words.contains("my-own-word"));
}

#[tokio::test]
async fn a_broken_line_does_not_count_as_a_wrong_name() {
    let smtp = SmtpSink::start().await;
    let imap = Doorkeeper::start("mira@icloud.com", true).await;
    let secret = password(SECRET);
    let login = FirstLogin::default().run(mira(&imap, &smtp), &secret);

    assert!(!matches!(
        login.await,
        Ok(_) | Err(MailError::Authentication(_))
    ));
    assert_eq!(imap.names(), ["mira"]);
}

#[tokio::test]
async fn a_mailbox_that_cannot_send_is_read_all_the_same() {
    let smtp = SmtpSink::start().await;
    smtp.answer("AUTH", "535 5.7.8 authentication failed\r\n");
    let imap = Doorkeeper::start("mira", false).await;
    let secret = password(SECRET);
    let login = FirstLogin::default().run(mira(&imap, &smtp), &secret);

    let refused = login.await.expect("a mailbox").sending;
    assert!(matches!(
        refused,
        Err(SendResult::Refused {
            what: Refused::Password,
            ..
        })
    ));
}

#[tokio::test]
async fn each_server_gets_only_its_own_password() {
    let smtp = SmtpSink::start().await;
    // Both names with the password for receiving.
    for login in [
        "AUTH PLAIN AG1pcmFAaWNsb3VkLmNvbQBhYmNkLWVmZ2gtaWprbC1tbm9w",
        "AUTH PLAIN AG1pcmEAYWJjZC1lZmdoLWlqa2wtbW5vcA==",
    ] {
        smtp.answer(login, "535 5.7.8 authentication failed");
    }
    let imap = Doorkeeper::start("mira", false).await;
    let (receiving, sending) = (password(SECRET), password("another-word"));
    let login = FirstLogin::default().run_with(mira(&imap, &smtp), &receiving, Some(&sending));
    assert_eq!(login.await.expect("a mailbox").sending, Ok(()));

    let login = FirstLogin::default().run(mira(&imap, &smtp), &receiving);
    assert!(login.await.expect("a mailbox").sending.is_err());
}
