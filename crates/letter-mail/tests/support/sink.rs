use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
};

/// Closes the line in place of an answer.
pub const CUT: &str = "";
/// Never answers.
pub const SILENCE: &str = "silence";
/// The step after the last line of a text.
pub const END: &str = "END";
/// The first bytes of a text.
pub const TEXT: &str = "TEXT";

/// A message whose whole text arrived, whatever was answered.
#[derive(Debug, Clone, Default)]
pub struct Taken {
    /// How the program introduced itself.
    pub greeting: String,
    pub sender: String,
    pub recipients: Vec<String>,
    pub text: String,
}

#[derive(Default)]
struct State {
    answers: Mutex<HashMap<&'static str, &'static str>>,
    taken: Mutex<Vec<Taken>>,
}

/// An SMTP server that takes everything, except where it was told otherwise.
pub struct SmtpSink {
    pub port: u16,
    state: Arc<State>,
}

impl SmtpSink {
    pub async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a listener");
        let port = listener.local_addr().expect("an address").port();
        let state = Arc::new(State::default());
        let shared = state.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(converse(stream, shared.clone()));
            }
        });
        Self { port, state }
    }

    /// From now on, a command, alone or as the whole line (or `TEXT` or `END`) gets this answer.
    pub fn answer(&self, step: &'static str, answer: &'static str) {
        let mut answers = self.state.answers.lock().expect("the answers");
        answers.insert(step, answer);
    }

    pub fn taken(&self) -> Vec<Taken> {
        self.state.taken.lock().expect("the messages").clone()
    }
}

async fn converse(stream: TcpStream, state: Arc<State>) -> std::io::Result<()> {
    let (reader, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader);
    writer.write_all(b"220 sink.test\r\n").await?;
    let mut mail = Taken::default();
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).await? == 0 {
            return Ok(());
        }
        let word = line.trim().split(' ').next().unwrap_or_default().to_owned();
        let address = line.split(['<', '>']).nth(1).unwrap_or_default().to_owned();
        let usual = match word.as_str() {
            "EHLO" => "250-sink.test\r\n250 AUTH PLAIN",
            "AUTH" => "235 ok",
            "DATA" => "354 go",
            _ => "250 ok",
        };
        let usual = {
            let answers = state.answers.lock().expect("the answers");
            answers.get(line.trim()).copied().unwrap_or(usual)
        };
        if !reply(&mut writer, &state, &word, usual).await? {
            return Ok(());
        }
        match word.as_str() {
            "EHLO" => mail.greeting = line.trim().to_owned(),
            "MAIL" => mail.sender = address,
            "RCPT" => mail.recipients.push(address),
            "DATA" if !read_text(&mut reader, &mut writer, &state, &mut mail).await? => {
                return Ok(());
            }
            _ => {}
        }
    }
}

/// Returns whether the line stands afterwards.
async fn read_text(
    reader: &mut (impl AsyncBufReadExt + Unpin),
    writer: &mut (impl AsyncWriteExt + Unpin),
    state: &State,
    mail: &mut Taken,
) -> std::io::Result<bool> {
    let breaks_early = state
        .answers
        .lock()
        .expect("the answers")
        .get(TEXT)
        .copied();
    if let Some(words) = breaks_early {
        reader.read_exact(&mut [0; 100]).await?;
        writer.write_all(format!("{words}\r\n").as_bytes()).await?;
        return Ok(false);
    }
    let mut line = String::new();
    while line != ".\r\n" {
        mail.text += &line;
        line.clear();
        if reader.read_line(&mut line).await? == 0 {
            return Ok(false);
        }
    }
    state
        .taken
        .lock()
        .expect("the messages")
        .push(std::mem::take(mail));
    reply(writer, state, END, "250 taken").await
}

async fn reply(
    writer: &mut (impl AsyncWriteExt + Unpin),
    state: &State,
    step: &str,
    usual: &str,
) -> std::io::Result<bool> {
    let other = state
        .answers
        .lock()
        .expect("the answers")
        .get(step)
        .copied();
    match other.unwrap_or(usual) {
        CUT => return Ok(false),
        SILENCE => std::future::pending().await,
        words => writer.write_all(format!("{words}\r\n").as_bytes()).await?,
    }
    Ok(true)
}
