//! A small server that treats folders as Gmail does: they are labels, All Mail
//! has everything, and the trash takes all labels off.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex},
};

use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
};

const INBOX: &str = "INBOX";
const ALL: &str = "[Gmail]/All Mail";
const TRASH: &str = "[Gmail]/Trash";
const FOLDERS: [(&str, &str); 4] = [
    ("", INBOX),
    ("\\All", ALL),
    ("\\Trash", TRASH),
    ("", "Bills"),
];

struct Mail {
    id: u64,
    raw: String,
    labels: BTreeSet<String>,
    is_trashed: bool,
    is_seen: bool,
    /// The server refuses every command that names it.
    is_stuck: bool,
}

impl Mail {
    fn is_in(&self, folder: &str) -> bool {
        match folder {
            TRASH => self.is_trashed,
            ALL => !self.is_trashed,
            folder => !self.is_trashed && self.labels.contains(label_of(folder)),
        }
    }
}

fn label_of(folder: &str) -> &str {
    if folder == INBOX { "\\Inbox" } else { folder }
}

#[derive(Default)]
struct Account {
    mail: Vec<Mail>,
    /// A message that returns to a folder gets a new number there.
    numbers: BTreeMap<(String, u32), u64>,
    last: u32,
}

impl Account {
    fn renumber(&mut self) {
        for (_, folder) in FOLDERS {
            for mail in &self.mail {
                let known = self
                    .numbers
                    .iter()
                    .find(|((name, _), id)| name == folder && **id == mail.id)
                    .map(|(number, _)| number.clone());
                match known {
                    None if mail.is_in(folder) => {
                        self.last += 1;
                        self.numbers.insert((folder.to_owned(), self.last), mail.id);
                    }
                    Some(number) if !mail.is_in(folder) => {
                        self.numbers.remove(&number);
                    }
                    _ => {}
                }
            }
        }
    }

    /// Numbers and messages of a folder, in order.
    fn listed(&self, folder: &str) -> Vec<(u32, u64)> {
        let here = self.numbers.iter().filter(|((name, _), _)| name == folder);
        here.map(|((_, uid), id)| (*uid, *id)).collect()
    }

    fn mail(&mut self, id: u64) -> &mut Mail {
        let mut mail = self.mail.iter_mut();
        mail.find(|mail| mail.id == id).expect("a message")
    }
}

pub struct Gmail {
    pub port: u16,
    account: Arc<Mutex<Account>>,
}

impl Gmail {
    pub async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a listener");
        let port = listener.local_addr().expect("an address").port();
        let account = Arc::new(Mutex::new(Account::default()));
        let shared = account.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(converse(stream, shared.clone()));
            }
        });
        Self { port, account }
    }

    pub fn deliver(&self, id: u64, labels: &[&str], raw: &str, is_stuck: bool) {
        let mut account = self.account.lock().expect("the account");
        account.mail.push(Mail {
            id,
            raw: raw.replace('\n', "\r\n"),
            labels: labels.iter().map(|&label| label.to_owned()).collect(),
            is_trashed: false,
            is_seen: false,
            is_stuck,
        });
        account.renumber();
    }

    /// The labels of a message; `None` when it is in the trash.
    pub fn labels(&self, id: u64) -> Option<Vec<String>> {
        let mut account = self.account.lock().expect("the account");
        let mail = account.mail(id);
        (!mail.is_trashed).then(|| mail.labels.iter().cloned().collect())
    }
}

async fn converse(stream: TcpStream, account: Arc<Mutex<Account>>) -> std::io::Result<()> {
    let (reader, mut writer) = stream.into_split();
    let mut lines = BufReader::new(reader).lines();
    writer.write_all(b"* OK ready\r\n").await?;
    let mut open = String::new();
    while let Some(line) = lines.next_line().await? {
        let (tag, command) = line.split_once(' ').unwrap_or((&line, ""));
        let (told, result) = {
            let mut account = account.lock().expect("the account");
            answer(command, &mut open, &mut account)
        };
        let answer = format!("{told}{tag} {result}\r\n");
        writer.write_all(answer.as_bytes()).await?;
    }
    Ok(())
}

fn quoted(command: &str) -> &str {
    command.split('"').nth(1).unwrap_or_default()
}

/// What the server tells, and the result of the command.
fn answer(command: &str, open: &mut String, account: &mut Account) -> (String, &'static str) {
    let words: Vec<&str> = command.split(' ').collect();
    let told = match words[0] {
        "CAPABILITY" => "* CAPABILITY IMAP4rev1 MOVE UIDPLUS X-GM-EXT-1\r\n".to_owned(),
        "LIST" => FOLDERS
            .iter()
            .map(|(attribute, name)| format!("* LIST ({attribute}) \"/\" \"{name}\"\r\n"))
            .collect(),
        "STATUS" => {
            let name = quoted(command);
            let count = account.listed(name).len();
            let next = account.last + 1;
            format!(
                "* STATUS \"{name}\" (MESSAGES {count} UIDNEXT {next} UIDVALIDITY 7 UNSEEN 1)\r\n"
            )
        }
        "EXAMINE" | "SELECT" => {
            quoted(command).clone_into(open);
            let (count, next) = (account.listed(open).len(), account.last + 1);
            format!(
                "* FLAGS (\\Seen)\r\n* OK [UIDVALIDITY 7]\r\n* {count} EXISTS\r\n* 0 RECENT\r\n\
                 * OK [UIDNEXT {next}]\r\n"
            )
        }
        "FETCH" => fetched(
            command,
            account,
            &by_position(words[1], &account.listed(open)),
        ),
        "UID" if words[1] == "SEARCH" => {
            let ids: Vec<u64> = words.iter().filter_map(|word| word.parse().ok()).collect();
            let hits = account.listed(open).into_iter();
            let hits: String = hits
                .filter(|(_, id)| ids.is_empty() || ids.contains(id))
                .map(|(uid, _)| format!(" {uid}"))
                .collect();
            format!("* SEARCH{hits}\r\n")
        }
        "UID" => {
            let mut chosen = account.listed(open);
            chosen.retain(|(uid, _)| is_in_set(words[2], *uid));
            let is_change = words[1] != "FETCH";
            if is_change && chosen.iter().any(|(_, id)| account.mail(*id).is_stuck) {
                return (String::new(), "NO [CANNOT] Not this one");
            }
            match words[1] {
                "FETCH" => fetched(command, account, &chosen),
                "STORE" => stored(command, words[3], account, &chosen),
                _ => moved(quoted(command), open, account, &chosen),
            }
        }
        _ => String::new(),
    };
    (told, "OK done")
}

fn is_in_set(set: &str, number: u32) -> bool {
    set.split(',').any(|run| {
        let (first, last) = run.split_once(':').unwrap_or((run, run));
        let read = |text: &str| text.parse::<u32>().unwrap_or(u32::MAX);
        (read(first)..=read(last)).contains(&number)
    })
}

fn by_position(set: &str, listed: &[(u32, u64)]) -> Vec<(u32, u64)> {
    let numbered = (1..).zip(listed);
    let chosen = numbered.filter(|(position, _)| is_in_set(set, *position));
    chosen.map(|(_, message)| *message).collect()
}

fn stored(command: &str, what: &str, account: &mut Account, chosen: &[(u32, u64)]) -> String {
    let on = what.starts_with('+');
    let inner = command.split(['(', ')']).nth(1).unwrap_or_default();
    let name = inner.trim_matches('"').to_owned();
    let mut told = String::new();
    for (uid, id) in chosen {
        let mail = account.mail(*id);
        if what.contains("X-GM-LABELS") {
            if on {
                mail.labels.insert(name.clone());
            } else {
                mail.labels.remove(&name);
            }
            told += &format!("* 1 FETCH (X-GM-LABELS () UID {uid})\r\n");
        } else if name == "\\Seen" {
            mail.is_seen = on;
        }
    }
    account.renumber();
    told
}

fn moved(to: &str, from: &str, account: &mut Account, chosen: &[(u32, u64)]) -> String {
    for (_, id) in chosen {
        let mail = account.mail(*id);
        mail.labels.remove(label_of(from));
        mail.is_trashed = to == TRASH;
        if to == TRASH {
            mail.labels.clear();
        } else if to != ALL {
            mail.labels.insert(label_of(to).to_owned());
        }
    }
    account.renumber();
    let there = account.listed(to);
    let (mut old, mut new) = (Vec::new(), Vec::new());
    for (uid, id) in chosen {
        old.push(uid.to_string());
        let number = there.iter().find(|(_, other)| other == id);
        new.push(number.expect("a number").0.to_string());
    }
    format!(
        "* OK [COPYUID 7 {} {}] Moved\r\n",
        old.join(","),
        new.join(",")
    )
}

fn fetched(command: &str, account: &Account, chosen: &[(u32, u64)]) -> String {
    let mut answer = String::new();
    for (uid, id) in chosen {
        let mail = account.mail.iter().find(|mail| mail.id == *id);
        let mail = mail.expect("a message");
        let flags = if mail.is_seen { "\\Seen" } else { "" };
        answer += &format!(
            "* 1 FETCH (UID {uid} FLAGS ({flags}) INTERNALDATE \"26-Dec-2026 10:00:00 +0000\" \
             X-GM-MSGID {id} RFC822.SIZE {}",
            mail.raw.len()
        );
        let header = mail.raw.split_inclusive("\r\n\r\n").next().unwrap_or("");
        if command.contains("[HEADER]") {
            answer += &format!(" BODY[HEADER] {{{}}}\r\n{header}", header.len());
        } else if command.contains("BODY.PEEK[]") {
            answer += &format!(" BODY[]<0> {{{}}}\r\n{}", mail.raw.len(), mail.raw);
        }
        answer += ")\r\n";
    }
    answer
}
