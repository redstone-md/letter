//! Places, cases and alerts over both stores. All mail is invented.

use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::{Account, AccountId, OwnAddress};
use letter_attention::{
    AlertBook, Case, CaseState, History, Ledger, MessageKey, Party, Place, ReturnItem,
};
use letter_mail::{
    DnsServers, FolderRole, LocalSignatureCheck, MailStore, MessageId, MessageState, MimeParser,
    ReadStage, SignatureVerifier,
};
use letter_work::WorkStore;
use tokio::runtime::Runtime;

use super::{Balance, Command, Decisions, Desk, Fault, Receipt};
use crate::app::spam_filter::SpamFilter;

mod at_once;
mod campaign;
mod commands;
mod crash;
mod forward;
mod groups;
mod in_order;
mod large;
mod learning;
mod lines;
mod outgrown;
mod people;
mod put_back;
mod quiet_reach;
mod quieting;
mod second_reader;
mod signatures;
mod stalled;
mod start_date;
mod telling;
mod undo;
mod waits;

const ME: &str = "ops@me.example";
const HOST: &str = "Host Nord <support@host-nord.example>";
const TICKET: &str = "Please send us your statement within 24 hours. \
     If we do not hear from you, the IP address may be locked.";

/// Both stores, and a program that can be started on them again and again.
struct Bench {
    store: Arc<MailStore>,
    work: Arc<WorkStore>,
    runtime: Runtime,
    dns: DnsServers,
}

impl Bench {
    fn new() -> Self {
        Self::on(WorkStore::in_memory().expect("a work store"))
    }

    fn on(work: WorkStore) -> Self {
        Self::with(MailStore::in_memory().expect("a mail store"), work)
    }

    fn with(store: MailStore, work: WorkStore) -> Self {
        let bench = Self {
            store: Arc::new(store),
            work: Arc::new(work),
            runtime: Runtime::new().expect("a runtime"),
            // Nobody listens there.
            dns: DnsServers::At(([127, 0, 0, 1], 9).into()),
        };
        let id = AccountId::from_address(ME);
        for role in FolderRole::STANDARD {
            let name = role.as_str();
            bench
                .store
                .save_folder(&id, name, name, role)
                .expect("a folder");
        }
        bench
            .work
            .set_read_back_to(&id, DateTime::UNIX_EPOCH)
            .expect("noted");
        // The provider is known from an earlier mail.
        let desk = bench.start();
        for days in [40, 30, 20, 10] {
            let text = "Your invoice is in your account. No action is needed.";
            bench.receive(HOST, "Invoice", text, TimeDelta::days(days));
        }
        desk.catch_up().expect("caught up");
        bench
    }

    /// A new start of the program on the same files.
    fn start(&self) -> Desk {
        let spam = Arc::new(SpamFilter::in_memory(0.95));
        let signatures = LocalSignatureCheck::new(
            self.store.clone(),
            SignatureVerifier::new(self.dns),
            self.runtime.handle().clone(),
        );
        let desk = Desk::new(self.store.clone(), self.work.clone(), spam, signatures);
        let mut account = Account::from_address("Ops", ME).expect("an account");
        account.result_servers = vec!["mx.me.example".into()];
        let alias = OwnAddress::new("sales@me.example");
        account.addresses = vec![alias.expect("an address")];
        desk.evidence.set_accounts(vec![account]);
        desk
    }

    /// Mail that has just come in, as synchronisation stores it.
    fn receive(&self, from: &str, subject: &str, text: &str, ago: TimeDelta) -> MessageId {
        self.store_as(true, from, subject, text, ago)
    }

    /// Stores a proven mail that is news or was on the server before.
    fn store_as(
        &self,
        is_news: bool,
        from: &str,
        subject: &str,
        text: &str,
        ago: TimeDelta,
    ) -> MessageId {
        self.store_to(ME, is_news, from, subject, text, ago)
    }

    fn store_to(
        &self,
        to: &str,
        is_news: bool,
        from: &str,
        subject: &str,
        text: &str,
        ago: TimeDelta,
    ) -> MessageId {
        let at = Utc::now() - ago;
        let date = at.to_rfc2822();
        let address = from.trim_end_matches('>');
        let domain = address.rsplit_once('@').expect("an address").1;
        let raw = format!(
            "Received: from out.{domain} (out.{domain} [198.51.100.9])\r\n\
             \tby mx.me.example with ESMTPS id 4XyZ; {date}\r\n\
             Authentication-Results: mx.me.example; dkim=pass header.d={domain}\r\n\
             From: {from}\r\nTo: {to}\r\nDate: {date}\r\n\
             Message-ID: <{}@{domain}>\r\nSubject: {subject}\r\n\
             Content-Type: text/plain; charset=utf-8\r\n\r\n{text}\r\n",
            ago.num_seconds(),
        );
        let message = MimeParser
            .parse(raw.as_bytes(), Some(at), ReadStage::Complete)
            .expect("a mail");
        let id = AccountId::from_address(ME);
        let inbox = self.store.folder_with_role(&id, FolderRole::Inbox);
        let inbox = inbox.expect("an inbox").id;
        let state = MessageState {
            uid: Some(u32::try_from(ago.num_seconds() + 1000).expect("a number")),
            ..MessageState::default()
        };
        let stored = if is_news {
            self.store.insert_news(&id, inbox, &message, state)
        } else {
            self.store.insert_message(&id, inbox, &message, state)
        };
        let id = stored.expect("stored").expect("a new mail");
        self.store.save_source(id, raw.as_bytes()).expect("kept");
        id
    }

    /// Mail whose headers alone were read so far.
    fn receive_early(&self, from: &str, subject: &str, ago: TimeDelta) -> MessageId {
        let raw = format!(
            "From: {from}\r\nTo: {ME}\r\nMessage-ID: <{}@early.example>\r\n\
             Subject: {subject}\r\n\r\n",
            ago.num_seconds()
        );
        let at = Some(Utc::now() - ago);
        let message = MimeParser.parse(raw.as_bytes(), at, ReadStage::Headers);
        let account = AccountId::from_address(ME);
        let inbox = self.store.folder_with_role(&account, FolderRole::Inbox);
        let inbox = inbox.expect("an inbox").id;
        let state = MessageState {
            uid: Some(5),
            stage: ReadStage::Headers,
            ..MessageState::default()
        };
        let message = message.expect("a mail");
        let stored = self.store.insert_message(&account, inbox, &message, state);
        stored.expect("stored").expect("a new mail")
    }

    /// The server has the mail in another folder now, and that was read first.
    fn copy_to(&self, id: MessageId, role: FolderRole) -> MessageId {
        let account = AccountId::from_address(ME);
        let folder = self.store.folder_with_role(&account, role);
        let folder = folder.expect("a folder").id;
        let raw = self.store.source(id).expect("read").expect("a source");
        let message = MimeParser.parse(&raw, None, ReadStage::Complete);
        let state = MessageState {
            uid: Some(9),
            ..MessageState::default()
        };
        let copy = self
            .store
            .insert_message(&account, folder, &message.expect("a mail"), state);
        self.store.move_message(id, folder).expect("moved");
        copy.expect("stored").expect("a copy")
    }

    /// The user wrote to somebody, which makes them known.
    fn write_to(&self, address: &str, ago: TimeDelta) {
        let raw = format!(
            "From: {ME}\r\nTo: {address}\r\nDate: {}\r\nMessage-ID: <{}@me.example>\r\n\
             Subject: Your tent\r\n\r\nYour tent is still here.\r\n",
            (Utc::now() - ago).to_rfc2822(),
            ago.num_seconds(),
        );
        let sent = MimeParser.parse(raw.as_bytes(), None, ReadStage::Complete);
        let account = AccountId::from_address(ME);
        let folder = self.store.folder_with_role(&account, FolderRole::Sent);
        let folder = folder.expect("a folder").id;
        let state = MessageState {
            uid: Some(u32::try_from(ago.num_seconds()).expect("a number")),
            seen: true,
            ..MessageState::default()
        };
        let sent = sent.expect("a mail");
        let stored = self.store.insert_message(&account, folder, &sent, state);
        stored.expect("stored");
    }

    fn key(&self, id: MessageId) -> MessageKey {
        self.store.message(id).expect("a message").key
    }

    fn place(&self, id: MessageId) -> Place {
        self.store.place_of(id).expect("a place")
    }

    fn cases(&self, state: CaseState) -> Vec<Case> {
        let cases = self.work.cases(state, DateTime::UNIX_EPOCH);
        cases.expect("cases")
    }

    /// Alerts that wait to be shown.
    fn alerts(&self) -> usize {
        AlertBook::due(self.work.as_ref()).expect("alerts").len()
    }

    fn assert_balance(&self, desk: &Desk) {
        let balance = Balance::check(&self.store, &desk.repair).expect("a balance");
        assert_eq!(balance.missing(), 0, "{balance:?}");
    }
}

fn is_from_host(case: &Case) -> bool {
    matches!(&case.content.party, Party::Organisation(id) if id.as_str() == "host-nord.example")
}

impl Decisions {
    pub fn carry_out_in_group(
        &self,
        item: ReturnItem,
        command: Command,
        group: &[MessageKey],
    ) -> Result<Receipt, Fault> {
        let receipt = self.write_down(item, command, group)?;
        self.follow_up(&receipt);
        Ok(receipt)
    }

    pub fn undo(&self, receipt: &Receipt) -> Result<(), Fault> {
        self.take_back(receipt)?;
        self.follow_undone(receipt)
    }
}
