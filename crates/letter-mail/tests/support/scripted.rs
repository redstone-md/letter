//! A small server that answers as Gmail does, in Gmail's order, and that can
//! break, refuse or garble at a chosen point. Dovecot offers none of it.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{
        TcpListener, TcpStream,
        tcp::{OwnedReadHalf, OwnedWriteHalf},
    },
};

/// A folder with its attribute, its name and its messages; UIDs start at 1.
type Folder = (&'static str, &'static str, Vec<String>);

/// A message with this line gets an answer that no client can read.
pub const GARBLED: &str = "X-Garbled: yes";
/// The body of a message with this line gets such an answer.
pub const GARBLED_BODY: &str = "X-Garbled-Body: yes";
/// A message with this line gets flags that no client can read.
pub const STRANGE_FLAGS: &str = "X-Strange: yes";

#[derive(Default)]
struct State {
    folders: Mutex<Vec<Folder>>,
    breaks_next_opening: AtomicBool,
    closed_folder: Mutex<String>,
    /// The beginning of commands that are refused for want of room.
    refused: Mutex<Option<&'static str>>,
    commands: Mutex<Vec<String>>,
    /// Searches as they came, and the only charset that they may have.
    searches: Mutex<Vec<Vec<u8>>>,
    charset: Mutex<Option<&'static str>>,
    quota: Mutex<&'static str>,
}

pub struct ScriptedServer {
    pub port: u16,
    state: Arc<State>,
}

impl ScriptedServer {
    pub async fn start(folders: Vec<Folder>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a listener");
        let port = listener.local_addr().expect("an address").port();
        let state = Arc::new(State {
            folders: Mutex::new(folders),
            ..State::default()
        });
        let shared = state.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(converse(stream, shared.clone()));
            }
        });
        Self { port, state }
    }

    pub fn deliver(&self, folder: &str, raw: String) {
        let mut folders = self.state.folders.lock().expect("the folders");
        let found = folders.iter_mut().find(|(_, name, _)| *name == folder);
        found.expect("a folder").2.push(raw);
    }

    pub fn refuse(&self, command: &'static str) {
        *self.state.refused.lock().expect("the command") = Some(command);
    }

    /// Searches in any other charset are refused from now on.
    pub fn read_only_charset(&self, charset: &'static str) {
        *self.state.charset.lock().expect("the charset") = Some(charset);
    }

    /// The lines before the end of the answer about the fill level.
    pub fn answer_quota(&self, lines: &'static str) {
        *self.state.quota.lock().expect("the lines") = lines;
    }

    /// How many commands began like this.
    pub fn count_of(&self, beginning: &str) -> usize {
        let commands = self.state.commands.lock().expect("the commands");
        let is_meant = |command: &&String| command.starts_with(beginning);
        commands.iter().filter(is_meant).count()
    }

    pub fn searches(&self) -> Vec<Vec<u8>> {
        self.state.searches.lock().expect("the searches").clone()
    }

    /// Commands that change something, in order, without their tags.
    pub fn changes(&self) -> Vec<String> {
        let commands = self.state.commands.lock().expect("the commands");
        let words = [
            "CREATE",
            "APPEND",
            "EXPUNGE",
            "UID COPY",
            "UID MOVE",
            "UID STORE",
        ];
        let words = words.into_iter().chain(["UID EXPUNGE"]);
        let is_change = |it: &&String| words.clone().any(|word| it.starts_with(word));
        commands.iter().filter(is_change).cloned().collect()
    }

    /// The connection ends while the next folder is being opened, after its
    /// UIDVALIDITY and before the number of its messages.
    pub fn break_next_opening(&self) {
        self.state
            .breaks_next_opening
            .store(true, Ordering::Relaxed);
    }

    /// The folder is listed and can no longer be opened.
    pub fn close_folder(&self, name: &str) {
        name.clone_into(&mut self.state.closed_folder.lock().expect("the name"));
    }
}

async fn converse(stream: TcpStream, state: Arc<State>) -> std::io::Result<()> {
    let (reader, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader);
    writer.write_all(b"* OK ready\r\n").await?;
    let mut open = String::new();
    while let Some(raw) = read_command(&mut reader, &mut writer).await? {
        let line = String::from_utf8_lossy(&raw).into_owned();
        let (tag, command) = line.split_once(' ').unwrap_or((&line, ""));
        if command == "IDLE" {
            writer.write_all(b"+ idling\r\n").await?;
            read_command(&mut reader, &mut writer).await?;
        }
        if command.starts_with("UID SEARCH") {
            let mut searches = state.searches.lock().expect("the searches");
            searches.push(raw[tag.len() + 1..].to_vec());
        }
        let charset = *state.charset.lock().expect("the charset");
        if let Some(charset) = charset
            && command.contains(" CHARSET ")
            && !command.contains(charset)
        {
            let answer = format!("{tag} NO [BADCHARSET ({charset})] unknown\r\n");
            writer.write_all(answer.as_bytes()).await?;
            continue;
        }
        let commands = &state.commands;
        commands.lock().expect("the commands").push(command.into());
        let refused = *state.refused.lock().expect("the command");
        if refused.is_some_and(|refused| command.starts_with(refused)) {
            let answer = format!("{tag} NO [OVERQUOTA] mailbox is full\r\n");
            writer.write_all(answer.as_bytes()).await?;
            continue;
        }
        let is_closed = command.starts_with("EXAMINE")
            && quoted(command) == *state.closed_folder.lock().expect("the name");
        if is_closed {
            writer
                .write_all(format!("{tag} NO refused\r\n").as_bytes())
                .await?;
            continue;
        }
        if command.starts_with("EXAMINE") {
            open = quoted(command);
            if state.breaks_next_opening.swap(false, Ordering::Relaxed) {
                return writer
                    .write_all(b"* FLAGS (\\Seen)\r\n* OK [UIDVALIDITY 7]\r\n")
                    .await;
            }
        }
        let answer = answer(command, &open, &state);
        writer
            .write_all(format!("{answer}{tag} OK done\r\n").as_bytes())
            .await?;
    }
    Ok(())
}

/// A line with the literals that it announces, or `None` at the end.
async fn read_command(
    reader: &mut BufReader<OwnedReadHalf>,
    writer: &mut OwnedWriteHalf,
) -> std::io::Result<Option<Vec<u8>>> {
    let mut command = Vec::new();
    loop {
        let start = command.len();
        if reader.read_until(b'\n', &mut command).await? == 0 {
            return Ok(None);
        }
        let line = String::from_utf8_lossy(&command[start..]).into_owned();
        let announced = line.trim_end().strip_suffix('}');
        let size = announced.and_then(|line| line.rsplit_once('{')?.1.parse().ok());
        let Some(size): Option<usize> = size else {
            command.truncate(command.trim_ascii_end().len());
            return Ok(Some(command));
        };
        writer.write_all(b"+ go on\r\n").await?;
        let mut literal = vec![0; size];
        reader.read_exact(&mut literal).await?;
        command.extend(literal);
    }
}

fn quoted(command: &str) -> String {
    command.split('"').nth(1).unwrap_or_default().to_owned()
}

fn answer(command: &str, open: &str, state: &State) -> String {
    let folders = state.folders.lock().expect("the folders");
    let messages = |name: &str| {
        let found = folders.iter().find(|(_, known, _)| *known == name);
        found.map(|(.., messages)| messages.clone())
    };
    let word = command.split(' ').next().unwrap_or_default();
    match word {
        "CAPABILITY" => "* CAPABILITY IMAP4rev1 IDLE QUOTA X-GM-EXT-1\r\n".to_owned(),
        "GETQUOTAROOT" => (*state.quota.lock().expect("the lines")).to_owned(),
        "LIST" => folders
            .iter()
            .map(|(attribute, name, _)| format!("* LIST ({attribute}) \"/\" \"{name}\"\r\n"))
            .collect(),
        "STATUS" => {
            let name = quoted(command);
            let count = messages(&name).unwrap_or_default().len();
            format!(
                "* STATUS \"{name}\" (MESSAGES {count} UIDNEXT {} UIDVALIDITY 7 UNSEEN {count})\r\n",
                count + 1
            )
        }
        "EXAMINE" => {
            let count = messages(open).unwrap_or_default().len();
            format!(
                "* FLAGS (\\Seen)\r\n* OK [UIDVALIDITY 7]\r\n* {count} EXISTS\r\n* 0 RECENT\r\n\
                 * OK [UIDNEXT {}]\r\n",
                count + 1
            )
        }
        "FETCH" => fetched(command, &messages(open).unwrap_or_default(), 1),
        "UID" if command.starts_with("UID FETCH") => {
            fetched(command, &messages(open).unwrap_or_default(), 2)
        }
        "UID" => {
            let count = messages(open).unwrap_or_default().len();
            let uids: String = (1..=count).map(|uid| format!(" {uid}")).collect();
            format!("* SEARCH{uids}\r\n")
        }
        _ => String::new(),
    }
}

/// `position` is the place of the sequence set in the command. Numbers and UIDs
/// are the same here.
fn fetched(command: &str, messages: &[String], position: usize) -> String {
    let set = command.split(' ').nth(position).unwrap_or_default();
    let is_asked = |number: usize| {
        set.split(',').any(|run| {
            let (first, last) = run.split_once(':').unwrap_or((run, run));
            let read = |text: &str| text.parse::<usize>().unwrap_or(usize::MAX);
            (read(first)..=read(last)).contains(&number)
        })
    };
    let mut answer = String::new();
    for (number, raw) in (1..).zip(messages).filter(|(number, _)| is_asked(*number)) {
        // The same mail has the same id in every folder.
        let id: usize = raw.bytes().map(usize::from).sum();
        let is_garbled = raw.contains(GARBLED)
            || (raw.contains(GARBLED_BODY) && command.contains("BODY.PEEK[]"));
        if is_garbled {
            answer += &format!("* {number} BOGUS\r\n");
            continue;
        }
        let flags = if raw.contains(STRANGE_FLAGS) {
            "\""
        } else {
            ""
        };
        answer += &format!(
            "* {number} FETCH (UID {number} FLAGS ({flags}) INTERNALDATE \"26-Dec-2026 10:00:00 +0000\" \
             X-GM-MSGID {id} RFC822.SIZE {}",
            raw.len()
        );
        let header = raw.split_inclusive("\r\n\r\n").next().unwrap_or_default();
        if command.contains("[HEADER]") {
            answer += &format!(" BODY[HEADER] {{{}}}\r\n{header}", header.len());
        } else if command.contains("BODY.PEEK[]") {
            answer += &format!(" BODY[]<0> {{{}}}\r\n{raw}", raw.len());
        }
        answer += ")\r\n";
    }
    answer
}
