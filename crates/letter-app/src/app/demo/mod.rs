//! Sample mail for `letter --demo`: twelve accounts, one of which cannot sign
//! in, a ticket among sixty notices of the same sender, and newsletters.

use std::collections::HashMap;

use chrono::{DateTime, NaiveTime, TimeDelta, Utc};
use letter_accounts::{Account, AccountId, complete_stamps};
use letter_attention::{
    AnswerWay, History, Ledger, MessageKey, ObjectKind, Organisation, OrganisationId, OwnObject,
    ReturnItem,
};
use letter_mail::{
    Address, Failure, FailureKind, FolderHealth, FolderRole, HealthLog, MessageState, MimeParser,
    ReadStage, RemoteCounts,
};
use rust_i18n::t;

mod files;
mod newsletter;
mod post;
mod repeated;
mod samples;
mod servers;
#[cfg(test)]
mod tests;
mod weekly;
mod world;

pub use newsletter::Pictures;

use self::{
    post::{Envelope, SERVER},
    samples::{SAMPLES, Sample},
    world::{ADDRESSES, IMPORTANT, Letter, OWNER, UNIVERSITY},
};
use super::{
    services::Services,
    triage::{Command, Wait},
};
use crate::shared::zone::local_zone;

pub fn accounts() -> Vec<Account> {
    let mut accounts: Vec<_> = ADDRESSES
        .iter()
        .filter_map(|address| Account::from_address(OWNER, address).ok())
        .map(|mut account| {
            account.result_servers = vec![SERVER.to_owned()];
            account
        })
        .collect();
    complete_stamps(&mut accounts);
    accounts
}

/// Fills empty stores in the same way as synchronisation does.
pub fn fill(services: &Services) -> anyhow::Result<()> {
    let world = World {
        services,
        accounts: accounts(),
        now: Utc::now(),
    };
    services.desk.evidence.set_accounts(world.accounts.clone());
    world.open_mailboxes()?;
    let mut mails = Vec::new();
    for sample in SAMPLES {
        mails.push(world.sample(sample)?);
    }
    for letter in world::letters() {
        mails.push(world.letter(letter.name, &letter));
    }
    let notices = world::notices().chain(repeated::repeated());
    mails.extend(notices.map(|(name, letter)| world.letter(&name, &letter)));
    mails.extend(weekly::mails(world.now));
    // Oldest first, so replies find the thread they belong to.
    mails.sort_by_key(|mail| mail.at);
    // What came last meets the decisions about earlier mail.
    let lately = world.now - LATELY;
    let latest = mails.split_off(mails.partition_point(|mail| mail.at < lately));
    let known = world.deliver_all(&mails, 1)?;
    services.desk.catch_up()?;
    world.decide(&known)?;
    world.deliver_all(&latest, u32::try_from(mails.len())? + 1)?;
    world.count_folders(mails.iter().chain(&latest))?;
    services.desk.catch_up()?;
    Ok(())
}

/// The latest mail arrives while the program runs, so it may alert.
const LATELY: TimeDelta = TimeDelta::minutes(30);

/// A mail on its way into the store.
struct Mail {
    name: String,
    account: &'static str,
    role: FolderRole,
    at: DateTime<Utc>,
    seen: bool,
    raw: Vec<u8>,
}

struct World<'a> {
    services: &'a Services,
    accounts: Vec<Account>,
    now: DateTime<Utc>,
}

impl World<'_> {
    fn open_mailboxes(&self) -> anyhow::Result<()> {
        let work = &self.services.work;
        for account in &self.accounts {
            let is_refused = account.address == UNIVERSITY;
            for role in FolderRole::STANDARD {
                let name = role.as_str();
                let store = &self.services.store;
                let folder = store.save_folder(&account.id, name, name, role)?;
                let last_ok = if is_refused {
                    self.now - TimeDelta::days(239)
                } else {
                    self.now - TimeDelta::minutes(3)
                };
                let counts = RemoteCounts {
                    compared_at: Some(last_ok),
                    ..RemoteCounts::default()
                };
                store.save_remote_counts(folder, &counts)?;
                work.save(&FolderHealth {
                    account: account.id.clone(),
                    remote_name: name.to_owned(),
                    role,
                    last_ok: Some(last_ok),
                    failing_since: is_refused.then_some(last_ok),
                    failure: is_refused.then(|| Failure {
                        kind: FailureKind::PasswordRefused,
                        detail: "Invalid credentials".to_owned(),
                    }),
                    next_try: None,
                })?;
            }
            work.set_read_back_to(&account.id, DateTime::UNIX_EPOCH)?;
        }
        for (kind, value) in [
            (ObjectKind::Host, "web-1"),
            (ObjectKind::Host, "db-2"),
            (ObjectKind::Address, "192.0.2.14"),
            (ObjectKind::Domain, "atelier-sol.example"),
        ] {
            let value = value.to_owned();
            work.save_own_object(&OwnObject { kind, value })?;
        }
        for (name, domain) in IMPORTANT {
            work.save_organisation(&Organisation {
                id: OrganisationId::new(domain),
                name: name.to_owned(),
                domains: vec![domain.to_owned()],
                is_important: true,
                may_wake: false,
                sends_infrastructure: true,
                panel: (name == "Host Nord").then(|| format!("https://panel.{domain}")),
                answer_way: AnswerWay::Unknown,
            })?;
        }
        Ok(())
    }

    /// A conversation in the language of the interface.
    fn sample(&self, sample: &Sample) -> anyhow::Result<Mail> {
        let at = self.now - TimeDelta::minutes(sample.minutes_ago);
        let subject = t!(format!("demo.{}.subject", sample.text));
        let body = t!(format!("demo.{}.body", sample.text));
        let (name, email) = sample.from.unwrap_or((OWNER, sample.account));
        let envelope = Envelope {
            name: sample.text,
            from: Address::new(name, email),
            to: sample.to,
            subject: &subject,
            at,
            answers: sample.parent,
            is_proven: sample.from.map(|_| sample.role != FolderRole::Spam),
            is_newsletter: sample.is_newsletter,
        };
        let account = self.accounts.iter().find(|it| it.address == sample.account);
        let raw = match account.filter(|_| !sample.files.is_empty()) {
            Some(account) => envelope.with_files(account, &body, sample.files)?,
            None if sample.is_newsletter => {
                envelope.designed(&body, &newsletter::design(&subject, &body))
            }
            None => envelope.plain(&body),
        };
        Ok(Mail {
            name: sample.text.to_owned(),
            account: sample.account,
            role: sample.role,
            at,
            seen: sample.seen,
            raw,
        })
    }

    /// A mail from a file, whose first line is the subject.
    fn letter(&self, name: &str, letter: &Letter) -> Mail {
        let at = self.now - TimeDelta::minutes(letter.minutes_ago);
        let (head, body) = letter.source.split_once('\n').unwrap_or_default();
        let is_sent = letter.role == FolderRole::Sent;
        let (from, to) = if is_sent {
            (Address::new(OWNER, letter.account), letter.person.1)
        } else {
            let (name, email) = letter.person;
            (Address::new(name, email), letter.account)
        };
        let raw = Envelope {
            name,
            from,
            to,
            subject: head.trim_start_matches("Subject:").trim(),
            at,
            answers: letter.answers,
            is_proven: (!is_sent).then_some(letter.is_proven),
            is_newsletter: letter.is_newsletter,
        }
        .plain(body.trim());
        Mail {
            name: name.to_owned(),
            account: letter.account,
            role: letter.role,
            at,
            seen: letter.seen,
            raw,
        }
    }

    fn deliver_all<'a>(
        &self,
        mails: &'a [Mail],
        first_uid: u32,
    ) -> anyhow::Result<HashMap<&'a str, MessageKey>> {
        let mut known = HashMap::new();
        for (uid, mail) in (first_uid..).zip(mails) {
            if let Some(key) = self.deliver(mail, uid)? {
                known.insert(mail.name.as_str(), key);
            }
        }
        Ok(known)
    }

    fn deliver(&self, mail: &Mail, uid: u32) -> anyhow::Result<Option<MessageKey>> {
        let store = &self.services.store;
        let account = AccountId::from_address(mail.account);
        let folder = store.folder_with_role(&account, mail.role)?;
        let Some(message) = MimeParser.parse(&mail.raw, Some(mail.at), ReadStage::Complete) else {
            return Ok(None);
        };
        let state = MessageState {
            uid: Some(uid),
            seen: mail.seen,
            ..MessageState::default()
        };
        let stored = if mail.role == FolderRole::Inbox && mail.at >= self.now - LATELY {
            store.insert_news(&account, folder.id, &message, state)?
        } else {
            store.insert_message(&account, folder.id, &message, state)?
        };
        let Some(id) = stored else {
            return Ok(None);
        };
        store.save_source(id, &mail.raw)?;
        Ok(Some(store.message(id)?.key))
    }

    /// What the owner decided before the demo begins.
    fn decide(&self, known: &HashMap<&str, MessageKey>) -> anyhow::Result<()> {
        let mut commands = vec![
            ("attack-0", Command::StayVisible),
            ("attack-over-0", Command::StayVisible),
            ("disk_earlier", Command::StayVisible),
            ("backup", Command::StayVisible),
            ("down-0", Command::StayVisible),
            ("up-0", Command::StayVisible),
            ("news", Command::StayVisible),
            ("tent-1", Command::Done),
            ("palette-1", Command::Done),
        ];
        let morning = NaiveTime::from_hms_opt(9, 0, 0).unwrap_or_default();
        let tomorrow = self.now.with_timezone(&local_zone()).date_naive() + TimeDelta::days(1);
        let until = tomorrow.and_time(morning).and_local_timezone(local_zone());
        if let Some(until) = until.earliest() {
            let wait = Wait {
                until: until.to_utc(),
                until_answer: false,
                note: String::new(),
            };
            commands.push(("library", Command::Later(wait)));
        }
        for (name, command) in commands {
            if let Some(key) = known.get(name) {
                let item = ReturnItem::Mail(key.clone());
                self.services.desk.decisions.carry_out(item, command)?;
            }
        }
        // What the decisions reach is done before the window opens.
        self.services.desk.catch_up()?;
        Ok(())
    }
}
