//! The lines below the command field.

use letter_accounts::AccountId;
use letter_mail::{Address, FolderRole, MailScope, MessageId, MessageSummary};
use rust_i18n::t;

use super::{
    commands::{Command, Group, all, fit},
    finder::{FileHit, Found, PersonHit},
};
use crate::{
    session::Session,
    shared::{
        dates::DateLabel,
        plural::{grouped, plural},
        ui::IconName,
    },
};

/// Places and commands that are shown beside mail.
const PLACES: usize = 4;
const COMMANDS: usize = 5;
/// The same while the field is empty.
const PROPOSED: usize = 6;

/// What Enter does with a line. It also tells the line from others, so that
/// the choice stays when more is found.
#[derive(Clone)]
pub enum Target {
    File {
        message: MessageId,
        index: usize,
        is_proven: bool,
    },
    Mail(MessageId),
    AllMail,
    Person(String),
    Scope(MailScope),
    Run(&'static Command),
    WriteTo(Address),
}

impl Target {
    pub fn is(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::File { message, index, .. },
                Self::File {
                    message: m,
                    index: i,
                    ..
                },
            ) => (message, index) == (m, i),
            (Self::Mail(one), Self::Mail(other)) => one == other,
            (Self::AllMail, Self::AllMail) => true,
            (Self::Person(one), Self::Person(other)) => one == other,
            (Self::Scope(one), Self::Scope(other)) => one == other,
            (Self::Run(one), Self::Run(other)) => std::ptr::eq(*one, *other),
            (Self::WriteTo(one), Self::WriteTo(other)) => one.is(&other.email),
            _ => false,
        }
    }
}

pub struct Item {
    pub target: Target,
    pub symbol: IconName,
    pub title: String,
    /// Beside the title, in a quiet colour.
    pub note: String,
    /// Its stamp stands in the line.
    pub account: Option<AccountId>,
    /// At the end of the line: a date or a number.
    pub end: String,
    /// Why it cannot be chosen now.
    pub hindrance: Option<&'static str>,
    pub is_unread: bool,
}

pub enum Row {
    Head(&'static str),
    Item(Item),
}

impl Item {
    fn new(target: Target, symbol: IconName, title: impl Into<String>) -> Self {
        Self {
            target,
            symbol,
            title: title.into(),
            note: String::new(),
            account: None,
            end: String::new(),
            hindrance: None,
            is_unread: false,
        }
    }

    fn command(command: &'static Command, session: &Session) -> Self {
        Self {
            hindrance: (command.hindrance)(session),
            ..Self::new(Target::Run(command), command.symbol, command.label())
        }
    }

    fn mail(mail: &MessageSummary) -> Self {
        let subject = if mail.subject.is_empty() {
            t!("mail.no_subject").into_owned()
        } else {
            mail.subject.clone()
        };
        Self {
            note: mail.from.display_name().to_owned(),
            account: Some(mail.account.clone()),
            end: DateLabel::new(mail.sent_at).short(),
            is_unread: !mail.state.seen,
            ..Self::new(Target::Mail(mail.id), IconName::Mail, subject)
        }
    }

    fn file(hit: &FileHit) -> Self {
        let target = Target::File {
            message: hit.file.message,
            index: hit.file.index,
            is_proven: hit.is_proven,
        };
        Self {
            note: hit.from.clone(),
            account: Some(hit.account.clone()),
            end: DateLabel::new(hit.at).short(),
            ..Self::new(target, IconName::Paperclip, hit.file.name.clone())
        }
    }

    fn person(hit: &PersonHit) -> Self {
        let count = if hit.has_more {
            t!("command.more_than", count = grouped(hit.mails)).into_owned()
        } else {
            plural("command.mails", hit.mails)
        };
        let known = hit.organisation.as_deref();
        let known = known.filter(|name| *name != hit.name);
        let mut note = known.unwrap_or_default().to_owned();
        if hit.name != hit.email {
            let gap = if note.is_empty() { "" } else { " · " };
            note = format!("{note}{gap}{}", hit.email);
        }
        Self {
            note,
            end: count,
            ..Self::new(
                Target::Person(hit.email.clone()),
                IconName::Users,
                hit.name.clone(),
            )
        }
    }
}

fn group(name: &'static str, items: Vec<Item>) -> Vec<Row> {
    let head = (!items.is_empty()).then_some(Row::Head(name));
    let items = items.into_iter().map(Row::Item);
    head.into_iter().chain(items).collect()
}

/// Commands alone, all of them while nothing is typed.
pub fn of_commands(typed: &str, session: &Session) -> Vec<Row> {
    if typed.trim().is_empty() {
        let groups = Group::ALL.into_iter().flat_map(|wanted| {
            let commands = all().filter(|command| command.group == wanted);
            let items = commands.map(|command| Item::command(command, session));
            group(wanted.key(), items.collect())
        });
        return groups.collect();
    }
    let items = matching(typed, |_| true).into_iter();
    let items = items.map(|command| Item::command(command, session));
    group("command.group.do", items.collect())
}

/// What can be done here, while nothing is typed.
pub fn proposed(session: &Session) -> Vec<Row> {
    let is_ready = |command: &&Command| (command.hindrance)(session).is_none();
    let ready = |group: Group| all().filter(move |it| it.group == group).filter(is_ready);
    // This field is open already.
    let program = ready(Group::Program).filter(|command| command.name != "command.do.find");
    let ready = ready(Group::Decide).take(PROPOSED).chain(program);
    let items = ready.map(|command| Item::command(command, session));
    group("command.group.do", items.collect())
}

/// Everything that fits: what the store found, and what is known here.
pub fn of_query(found: Option<&Found>, words: &str, session: &Session) -> Vec<Row> {
    let mut rows = Vec::new();
    if let Some(found) = found {
        let files = found.files.iter().map(Item::file);
        rows.extend(group("command.group.files", files.collect()));
        let results = &found.results;
        let mails = results.messages.iter();
        let mut mails: Vec<_> = mails.map(Item::mail).collect();
        if results.total > 0 {
            let label = if results.has_more {
                t!("command.all_capped", count = grouped(results.total)).into_owned()
            } else {
                plural("command.all", results.total)
            };
            mails.push(Item::new(Target::AllMail, IconName::Search, label));
        }
        rows.extend(group("command.group.mail", mails));
        let people = found.people.iter().map(Item::person);
        rows.extend(group("command.group.people", people.collect()));
    }
    rows.extend(group("command.group.places", places(words, session)));
    let commands = matching(words, |command| command.group != Group::Go);
    let commands = commands.into_iter().take(COMMANDS);
    let mut commands: Vec<_> = commands
        .map(|command| Item::command(command, session))
        .collect();
    let first = found.and_then(|found| found.people.first());
    commands.extend(first.map(|hit| {
        let to = Address::new(known_name(hit), hit.email.clone());
        let label = t!("command.write_to", name = hit.name).into_owned();
        Item::new(Target::WriteTo(to), IconName::Compose, label)
    }));
    rows.extend(group("command.group.do", commands));
    rows
}

/// Empty when only the address is known.
fn known_name(hit: &PersonHit) -> &str {
    if hit.name == hit.email { "" } else { &hit.name }
}

/// The best first.
fn matching(typed: &str, is_wanted: impl Fn(&Command) -> bool) -> Vec<&'static Command> {
    let fitting = all().filter(|command| is_wanted(command));
    let mut fitting: Vec<_> = fitting
        .filter_map(|command| Some((command.fit(typed)?, command)))
        .collect();
    fitting.sort_by_key(|(rank, _)| *rank);
    fitting.into_iter().map(|(_, command)| command).collect()
}

/// Views, accounts and folders.
fn places(words: &str, session: &Session) -> Vec<Item> {
    let views = matching(words, |command| command.group == Group::Go);
    let views = views.into_iter().map(|it| Item::command(it, session));
    let accounts = session.accounts.iter().filter_map(|account| {
        let names = format!("{} {}", account.stamp.short_name(), account.address);
        fit(words, &account.name, &names)?;
        let scope = MailScope::Role {
            account: Some(account.id.clone()),
            role: FolderRole::Inbox,
        };
        let label = t!("command.account", account = account.address).into_owned();
        Some(Item {
            account: Some(account.id.clone()),
            ..Item::new(Target::Scope(scope), IconName::Inbox, label)
        })
    });
    let folders = session.mail.folders.iter().filter_map(|folder| {
        fit(words, &folder.display_name, "")?;
        let label = folder.display_name.clone();
        Some(Item {
            account: Some(folder.account.clone()),
            ..Item::new(
                Target::Scope(MailScope::Folder(folder.id)),
                IconName::Folder,
                label,
            )
        })
    });
    views.chain(accounts).chain(folders).take(PLACES).collect()
}
