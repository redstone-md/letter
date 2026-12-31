//! Hands over one encoded message and says how it ended.
//!
//! The library sends a message in one step and does not say how far it came. The
//! steps are taken here one by one, because only one moment leaves doubt: after
//! the end of the text and before the answer.

use std::{
    fmt::Display,
    pin::pin,
    slice::Chunks,
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

use letter_accounts::{Account, Credential, Security};
use lettre::{
    Address,
    transport::smtp::{
        Error,
        client::AsyncSmtpConnection,
        commands::{Data, Mail, Rcpt},
        extension::{Extension, MailBodyParameter, MailParameter},
        response::{Response, Severity},
    },
};
use tokio::time::timeout;

use super::{super::trust, SmtpSender, answers::Fault, greeting, login};
use crate::domain::outgoing::{OutgoingMail, Refused, SendResult};

/// How much of the text goes out at once. Each part proves that the line moves.
const PART: usize = 16 * 1024;
/// How long a server that closed the line in the middle of the text is asked
/// for the reason, and how long a goodbye may take.
const AFTERWARDS: Duration = Duration::from_secs(3);

/// How long the parts of a conversation may take. The defaults are close to
/// RFC 5321, 4.5.3.2: giving up early on the last answer makes doubt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmtpPatience {
    /// Until the connection stands, is encrypted and the server has greeted.
    pub connect: Duration,
    /// For the login and for each address.
    pub command: Duration,
    /// Without any progress while the text goes out.
    pub text: Duration,
    /// For the answer after the text.
    pub answer: Duration,
}

impl Default for SmtpPatience {
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(60),
            command: Duration::from_secs(2 * 60),
            text: Duration::from_secs(3 * 60),
            answer: Duration::from_secs(10 * 60),
        }
    }
}

impl SmtpSender {
    /// Hands over a message once. It never tries again by itself.
    pub async fn transmit(
        self,
        account: &Account,
        credential: &Credential,
        mail: &OutgoingMail,
    ) -> SendResult {
        let mut line = match self.connect(account).await {
            Ok(line) => line,
            Err(fault) => return fault.at_start(),
        };
        let mut result = self.log_in(&mut line, account, credential).await;
        if result.is_ok() {
            result = self.address(&mut line, mail).await;
        }
        if result.is_ok() {
            result = self.hand_over(&mut line, mail).await;
        }
        // The result is known. It must not wait for a goodbye, because it is
        // lost when the program ends now.
        tokio::spawn(async move { timeout(AFTERWARDS, line.abort()).await });
        result.err().unwrap_or(SendResult::Accepted)
    }

    /// Whether the server lets this user in. Nothing is sent.
    pub async fn check(self, account: &Account, credential: &Credential) -> Result<(), SendResult> {
        let mut line = self.connect(account).await.map_err(Fault::at_start)?;
        let result = self.log_in(&mut line, account, credential).await;
        tokio::spawn(async move { timeout(AFTERWARDS, line.abort()).await });
        result
    }

    async fn connect(self, account: &Account) -> Result<AsyncSmtpConnection, Fault> {
        let server = &account.smtp;
        let me = greeting();
        let work = async {
            let encryption = match server.security {
                Security::Plain => None,
                Security::Tls | Security::StartTls => Some(trust::for_smtp(server)?),
            };
            let (at_once, later) = match server.security {
                Security::StartTls => (None, encryption),
                Security::Plain | Security::Tls => (encryption, None),
            };
            let address = (server.host.as_str(), server.port);
            let mut line =
                AsyncSmtpConnection::connect_tokio1(address, None, &me, at_once, None).await?;
            if let Some(encryption) = later {
                line.starttls(encryption, &me).await?;
            }
            Ok(line)
        };
        within(self.patience.connect, work).await
    }

    async fn log_in(
        self,
        line: &mut AsyncSmtpConnection,
        account: &Account,
        credential: &Credential,
    ) -> Result<(), SendResult> {
        let (credentials, mechanisms) = login(account, credential);
        within(self.patience.command, line.auth(&mechanisms, &credentials))
            .await
            .map(drop)
            .map_err(|fault| fault.without(credential).at_login())
    }

    async fn address(
        self,
        line: &mut AsyncSmtpConnection,
        mail: &OutgoingMail,
    ) -> Result<(), SendResult> {
        let knows_all_letters = line.server_info().supports_feature(Extension::SmtpUtfEight);
        let read = |address: &str, what: fn(String) -> Refused| {
            let refused = |reason: String| SendResult::Refused {
                what: what(address.to_owned()),
                reason,
            };
            if !address.is_ascii() && !knows_all_letters {
                return Err(refused("the server cannot send to such addresses".into()));
            }
            address
                .parse::<Address>()
                .map_err(|error| refused(error.to_string()))
        };
        let sender = read(&mail.sender, Refused::Sender)?;
        let recipients = mail
            .recipients
            .iter()
            .map(|recipient| read(recipient, Refused::Recipient))
            .collect::<Result<Vec<_>, _>>()?;
        let mut options = Vec::new();
        if [&sender].into_iter().chain(&recipients).any(has_accents) {
            options.push(MailParameter::SmtpUtfEight);
        }
        if !mail.raw.is_ascii() {
            if !line.server_info().supports_feature(Extension::EightBitMime) {
                return Err(SendResult::Refused {
                    what: Refused::Message,
                    reason: "the server takes only text encoded as ASCII".into(),
                });
            }
            options.push(MailParameter::Body(MailBodyParameter::EightBitMime));
        }
        self.ask(line, Mail::new(Some(sender), options))
            .await
            .map_err(|fault| fault.at_sender(&mail.sender))?;
        // One refused address stops the message for all. Otherwise the user
        // would have to find out who got it.
        for (recipient, name) in recipients.into_iter().zip(&mail.recipients) {
            self.ask(line, Rcpt::new(recipient, Vec::new()))
                .await
                .map_err(|fault| fault.at_recipient(name, &mail.sender))?;
        }
        Ok(())
    }

    async fn hand_over(
        self,
        line: &mut AsyncSmtpConnection,
        mail: &OutgoingMail,
    ) -> Result<(), SendResult> {
        let ready = self
            .ask(line, Data)
            .await
            .map_err(|fault| fault.at_text(&mail.sender))?;
        if ready.code().severity != Severity::PositiveIntermediate {
            return Err(Fault::unexpected("the server did not ask for the text").at_start());
        }
        let progress = Progress::of(&mail.raw);
        let fault = match self.write(line, &progress, &mail.raw).await {
            Ok(answer) if answer.code().severity == Severity::PositiveCompletion => return Ok(()),
            Ok(_) => Fault::unexpected("the server gave an answer that does not belong here"),
            Err(fault) => fault,
        };
        if fault.is_answer() {
            return Err(fault.at_text(&mail.sender));
        }
        if progress.is_complete() {
            return Err(fault.after_text());
        }
        // Without its end a text is thrown away (RFC 5321, 4.1.1.4). A server that
        // finds it too large may have said so before it closed the line.
        let reason = within(AFTERWARDS, line.read_response()).await.err();
        let reason = reason.filter(Fault::is_answer).unwrap_or(fault);
        Err(reason.at_text(&mail.sender))
    }

    /// Writes the text and waits for the answer, as long as something moves.
    async fn write(
        self,
        line: &mut AsyncSmtpConnection,
        progress: &Progress,
        raw: &[u8],
    ) -> Result<Response, Fault> {
        let mut sending = pin!(line.message_iter(Parts {
            parts: raw.chunks(PART),
            progress,
        }));
        loop {
            let before = progress.taken();
            let patience = if progress.is_complete() {
                self.patience.answer
            } else {
                self.patience.text
            };
            match timeout(patience, &mut sending).await {
                Ok(done) => return done.map_err(Fault::from),
                Err(_) if progress.taken() == before => return Err(Fault::silence()),
                Err(_) => {}
            }
        }
    }

    async fn ask(
        self,
        line: &mut AsyncSmtpConnection,
        command: impl Display,
    ) -> Result<Response, Fault> {
        within(self.patience.command, line.command(command)).await
    }
}

fn has_accents(address: &Address) -> bool {
    let address: &str = address.as_ref();
    !address.is_ascii()
}

async fn within<T>(
    limit: Duration,
    work: impl Future<Output = Result<T, Error>>,
) -> Result<T, Fault> {
    match timeout(limit, work).await {
        Ok(done) => done.map_err(Fault::from),
        Err(_) => Err(Fault::silence()),
    }
}

/// How many parts of the text were asked for. The library asks for the next one
/// when the one before is written, and for one too many before it writes the end.
struct Progress {
    taken: AtomicUsize,
    parts: usize,
}

impl Progress {
    fn of(raw: &[u8]) -> Self {
        Self {
            taken: AtomicUsize::new(0),
            parts: raw.len().div_ceil(PART),
        }
    }

    fn taken(&self) -> usize {
        self.taken.load(Ordering::Relaxed)
    }

    fn is_complete(&self) -> bool {
        self.taken() > self.parts
    }
}

struct Parts<'a> {
    parts: Chunks<'a, u8>,
    progress: &'a Progress,
}

impl<'a> Iterator for Parts<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<Self::Item> {
        self.progress.taken.fetch_add(1, Ordering::Relaxed);
        self.parts.next()
    }
}
