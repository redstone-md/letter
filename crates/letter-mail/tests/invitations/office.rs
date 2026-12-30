//! An account with invitations.

use std::{cell::Cell, sync::Arc};

use letter_accounts::{Account, Endpoint, OwnAddress, Security};
use letter_core::{Attendance, FactRecord, Standing};
use letter_mail::{
    AnalysisRecord, AnswerError, FolderRole, Invitations, MailStore, Meeting, MeetingAnswer,
    MessageId, MessageState, MimeParser, OutgoingMail, ReadStage,
};

pub const ORGANISER: &str = "md@example.com";
/// An address of the user, not the main one.
pub const INVITED: &str = "info@firm.example";

pub struct Office {
    pub account: Account,
    pub store: Arc<MailStore>,
    last_uid: Cell<u32>,
}

impl Office {
    pub fn new() -> Self {
        Self::with(MailStore::in_memory().expect("a store"))
    }

    pub fn with(store: MailStore) -> Self {
        let endpoint = Endpoint::new("127.0.0.1", 1, Security::Plain, "me@example.org");
        let mut account =
            Account::new("Me", "me@example.org", endpoint.clone(), endpoint).expect("an account");
        let alias = OwnAddress::new(INVITED).expect("an address");
        account.set_address(alias).expect("an own address");
        Self {
            account,
            store: Arc::new(store),
            last_uid: Cell::new(0),
        }
    }

    pub fn receive(&self, raw: &str) -> MessageId {
        self.add(FolderRole::Inbox, raw.as_bytes())
    }

    pub fn add(&self, role: FolderRole, raw: &[u8]) -> MessageId {
        let owner = &self.account.id;
        let folder = self
            .store
            .save_folder(owner, role.as_str(), role.as_str(), role)
            .expect("a folder");
        let message = MimeParser
            .parse(raw, None, ReadStage::Complete)
            .expect("a message");
        self.last_uid.set(self.last_uid.get() + 1);
        let state = MessageState {
            uid: Some(self.last_uid.get()),
            stage: ReadStage::Complete,
            ..MessageState::default()
        };
        let id = self
            .store
            .insert_message(owner, folder, &message, state)
            .expect("a store")
            .expect("a new message");
        self.store.save_source(id, raw).expect("a stored source");
        id
    }

    /// Stores what the analysis found out about the sender.
    pub fn judge(&self, id: MessageId, standing: Standing) {
        let record = FactRecord {
            kind: FactRecord::STANDING.into(),
            value: standing.word().into(),
            source: None,
        };
        let analysis = AnalysisRecord {
            records: vec![record],
            ..AnalysisRecord::default()
        };
        self.store.save_analysis(id, &analysis).expect("a store");
    }

    pub fn meeting(&self, id: MessageId) -> Meeting {
        let meeting = self.store.meeting(id).expect("a store");
        meeting.expect("a meeting")
    }

    pub fn answer(
        &self,
        id: MessageId,
        attendance: Attendance,
    ) -> Result<OutgoingMail, AnswerError> {
        let answer = MeetingAnswer {
            attendance,
            subject: "Accepted: Porada".into(),
            text: "Přijdu.".into(),
        };
        Invitations::new(self.store.clone()).answer(&self.account, id, &answer)
    }
}

/// A mail about the meeting `42@example.com`.
pub struct Notice {
    pub from: &'static str,
    pub method: &'static str,
    pub sequence: u32,
    /// The hour in which it was written.
    pub hour: u32,
    /// More lines of the event.
    pub event: String,
}

impl Notice {
    pub fn new(method: &'static str, sequence: u32, hour: u32) -> Self {
        Self {
            from: ORGANISER,
            method,
            sequence,
            hour,
            event: format!("ATTENDEE;PARTSTAT=NEEDS-ACTION:mailto:{INVITED}\r\n"),
        }
    }

    pub fn raw(&self) -> String {
        let Self {
            from,
            method,
            sequence,
            hour,
            event,
        } = self;
        format!(
            "From: <{from}>\r\nTo: <{INVITED}>\r\nSubject: Porada\r\n\
             Message-ID: <{method}-{sequence}-{hour}-{from}>\r\n\
             Date: Sat, 26 Dec 2026 {hour:02}:00:00 +0000\r\nMIME-Version: 1.0\r\n\
             Content-Type: text/calendar; charset=utf-8; method={method}\r\n\
             Content-Transfer-Encoding: 8bit\r\n\r\n\
             BEGIN:VCALENDAR\r\nVERSION:2.0\r\nMETHOD:{method}\r\n\
             BEGIN:VTIMEZONE\r\nTZID:Office\r\nBEGIN:STANDARD\r\nDTSTART:19700101T000000\r\n\
             TZOFFSETFROM:+0100\r\nTZOFFSETTO:+0100\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\n\
             BEGIN:VEVENT\r\nUID:42@example.com\r\nSEQUENCE:{sequence}\r\n\
             DTSTAMP:20261226T{hour:02}0000Z\r\nSUMMARY:Porada\\, část 2\r\n\
             DTSTART;TZID=Office:20270107T100000\r\nDTEND;TZID=Office:20270107T104500\r\n\
             ORGANIZER;CN=\"Dvořáková, M.\":mailto:{ORGANISER}\r\n{event}\
             END:VEVENT\r\nEND:VCALENDAR\r\n"
        )
    }
}
