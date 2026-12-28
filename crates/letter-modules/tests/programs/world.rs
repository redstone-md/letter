//! A mailbox, a user who chose something, and a program that is connected.

use std::sync::{Arc, Mutex};

use chrono::{Local, NaiveDate};
use letter_core::{
    AccessDay, AccessLog, AccessUse, AccountId, ContentMark, FactRecord, MailKind, PortError,
};
use letter_mail::{
    AnalysisRecord, FolderRole, IncomingMessage, MailStore, MessageId, MessageState, MimeParser,
    ReadStage,
};
use letter_modules::{MailMcpServer, ProgramAccess, ProgramRights};
use rmcp::{
    RoleClient, ServiceExt,
    model::{CallToolRequestParams, ClientCapabilities, ClientConfig, Implementation},
    service::RunningService,
};
use serde_json::{Value, json};

pub const ME: &str = "me@example.com";
pub const WORK: &str = "work@example.com";

pub fn account(address: &str) -> AccountId {
    AccountId::from_address(address)
}

pub fn access(accounts: &[&str]) -> ProgramAccess {
    ProgramAccess {
        accounts: accounts.iter().map(|address| account(address)).collect(),
        security_mail: false,
    }
}

pub fn kind(kind: MailKind) -> FactRecord {
    fact(FactRecord::TYPE, kind.word())
}

pub fn mark(mark: ContentMark) -> FactRecord {
    fact(FactRecord::MARK, mark.word())
}

fn fact(kind: &str, value: &str) -> FactRecord {
    FactRecord {
        kind: kind.into(),
        value: value.into(),
        source: None,
    }
}

pub fn letter(subject: &str, text: &str) -> IncomingMessage {
    let source = format!(
        "From: Ann <ann@example.org>\r\nTo: {ME}\r\nSubject: {subject}\r\n\
         Message-ID: <{subject}@example.org>\r\nDate: Mon, 09 Mar 2026 10:00:00 +0000\r\n\
         \r\n{text}\r\n"
    );
    MimeParser
        .parse(source.as_bytes(), None, ReadStage::Complete)
        .expect("a message")
}

/// What the user chose last.
#[derive(Clone, Default)]
pub struct Choice(pub Arc<Mutex<ProgramAccess>>);

impl Choice {
    pub fn set(&self, access: ProgramAccess) {
        *self.0.lock().expect("choice") = access;
    }
}

impl ProgramRights for Choice {
    fn current(&self) -> Result<ProgramAccess, PortError> {
        Ok(self.0.lock().expect("choice").clone())
    }
}

#[derive(Default)]
pub struct Notes {
    pub lines: Mutex<Vec<AccessDay>>,
    pub is_broken: Mutex<bool>,
}

impl AccessLog for Notes {
    fn note(&self, program: &str, day: NaiveDate, used: &AccessUse) -> Result<(), PortError> {
        if *self.is_broken.lock().expect("state") {
            return Err(PortError::unavailable("the disk is full"));
        }
        self.lines.lock().expect("lines").push(AccessDay {
            program: program.into(),
            day,
            total: used.clone(),
        });
        Ok(())
    }

    fn since(&self, _: NaiveDate) -> Result<Vec<AccessDay>, PortError> {
        Ok(self.lines.lock().expect("lines").clone())
    }
}

pub struct World {
    pub store: Arc<MailStore>,
    pub choice: Choice,
    pub notes: Arc<Notes>,
}

impl World {
    pub fn new(access: ProgramAccess) -> Self {
        let choice = Choice::default();
        choice.set(access);
        Self {
            store: Arc::new(MailStore::in_memory().expect("a store")),
            choice,
            notes: Arc::default(),
        }
    }

    pub fn add(&self, address: &str, message: &IncomingMessage, stage: ReadStage) -> MessageId {
        let account = account(address);
        let folder = self
            .store
            .save_folder(&account, "INBOX", "Inbox", FolderRole::Inbox)
            .expect("a folder");
        let state = MessageState {
            stage,
            ..MessageState::default()
        };
        self.store
            .insert_message(&account, folder, message, state)
            .expect("stored")
            .expect("new")
    }

    pub fn analysed(&self, id: MessageId, records: Vec<FactRecord>) {
        let record = AnalysisRecord {
            records,
            ..AnalysisRecord::default()
        };
        self.store.save_analysis(id, &record).expect("analysed");
    }

    /// Mail that was read and analysed completely.
    pub fn mail(&self, address: &str, subject: &str, records: Vec<FactRecord>) -> MessageId {
        let text = format!("words of {subject}");
        let id = self.add(address, &letter(subject, &text), ReadStage::Complete);
        self.analysed(id, records);
        id
    }

    pub async fn connect(&self, name: &str) -> Program {
        let server =
            MailMcpServer::with_access(self.store.clone(), self.choice.clone(), self.notes.clone());
        let (here, there) = tokio::io::duplex(64 * 1024);
        tokio::spawn(async move {
            let service = server.serve(there).await.expect("a server");
            service.waiting().await.expect("an end");
        });
        let info = ClientConfig::new(
            ClientCapabilities::default(),
            Implementation::new(name, "1"),
        );
        Program(info.serve(here).await.expect("a connection"))
    }

    pub fn noted(&self) -> Vec<(String, u32, u32, Vec<String>)> {
        let today = Local::now().date_naive();
        let lines = self.notes.lines.lock().expect("lines");
        lines
            .iter()
            .map(|line| {
                // Midnight may pass while the test runs.
                assert!((today - line.day).num_days() <= 1);
                let accounts = line.total.accounts.iter().map(ToString::to_string);
                (
                    line.program.clone(),
                    line.total.searches,
                    line.total.mails,
                    accounts.collect(),
                )
            })
            .collect()
    }
}

pub struct Program(RunningService<RoleClient, ClientConfig>);

impl Program {
    /// The answer of a tool, or its refusal.
    pub async fn call(&self, tool: &'static str, arguments: Value) -> Result<Value, String> {
        let arguments = arguments.as_object().cloned().unwrap_or_default();
        let request = CallToolRequestParams::new(tool).with_arguments(arguments);
        let result = self.0.call_tool(request).await.expect("an answer");
        let text = result.content[0].as_text().expect("text").text.clone();
        if result.is_error == Some(true) {
            return Err(text);
        }
        Ok(serde_json::from_str(&text).expect("JSON"))
    }

    pub async fn subjects(&self, tool: &'static str) -> Vec<String> {
        let rows = self.call(tool, json!({ "query": "words" })).await;
        let rows = rows.expect("a list");
        let rows = rows.as_array().expect("rows").iter();
        rows.map(|row| row["subject"].as_str().expect("a subject").to_owned())
            .collect()
    }

    pub async fn read(&self, id: MessageId) -> Result<Value, String> {
        self.call("read_message", json!({ "id": id.0 })).await
    }
}
