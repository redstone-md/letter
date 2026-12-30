//! The lines below the command field.

use letter_mail::{Address, FolderRole, MailScope};
use rust_i18n::t;

use super::{
    asking::{Press, button_label},
    commands::{Command, Group, all, fit},
    finder::{Found, PersonHit},
    item::{Item, Target},
};
use crate::{
    session::Session,
    shared::{
        plural::{grouped, plural},
        ui::IconName,
    },
};

/// Places and commands that are shown beside mail.
const PLACES: usize = 4;
const COMMANDS: usize = 5;
/// The same while the field is empty.
const PROPOSED: usize = 6;

pub enum Row {
    Head(&'static str),
    Item(Item),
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
    let acts = ready(Group::Decide).take(PROPOSED).chain(program);
    let items = |commands: &mut dyn Iterator<Item = &'static Command>| {
        commands
            .map(|command| Item::command(command, session))
            .collect()
    };
    // Where to go stands first: Enter in an empty field decides about nothing.
    let mut rows = group("command.group.go", items(&mut ready(Group::Go)));
    rows.extend(group("command.group.do", items(&mut acts.into_iter())));
    rows
}

/// Everything that fits: what the store found, and what is known here.
pub fn of_query(
    found: Option<&Found>,
    words: &str,
    press: Option<Press>,
    session: &Session,
) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut thrown_out: Vec<Item> = Vec::new();
    if let Some(found) = found {
        let files = found.files.iter();
        let files = files.map(|hit| Item::file(hit).thrown_out(hit.out));
        let (out_files, files) = files.partition(|item: &Item| item.is_out);
        rows.extend(group("command.group.files", files));
        let results = &found.results;
        let mails = results.messages.iter().zip(&found.outs);
        let mails = mails.map(|(mail, out)| Item::mail(mail).thrown_out(*out));
        let (out_mails, mut mails): (Vec<_>, Vec<_>) = mails.partition(|item| item.is_out);
        thrown_out.extend(out_files);
        thrown_out.extend(out_mails);
        let on_servers = found.beyond.mails.iter();
        let on_servers = on_servers.map(|(mail, out)| Item::mail(mail).thrown_out(*out));
        let (out_there, mut on_servers): (Vec<_>, Vec<_>) =
            on_servers.partition(|item| item.is_out);
        thrown_out.extend(out_there);
        let total = results.total + found.beyond.total as u64;
        if total > 0 {
            let label = if results.has_more {
                t!("command.all_capped", count = grouped(total)).into_owned()
            } else {
                plural("command.all", total)
            };
            let last = if on_servers.is_empty() {
                &mut mails
            } else {
                &mut on_servers
            };
            last.push(Item::new(Target::AllMail, IconName::Search, label));
        }
        rows.extend(group("command.group.mail", mails));
        rows.extend(group("command.group.beyond", on_servers));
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
    rows.extend(press.into_iter().flat_map(ask_servers));
    rows.extend(group("command.group.out", thrown_out));
    rows
}

/// Below all that was found, so that Enter means it only when nothing else is
/// there.
fn ask_servers(press: Press) -> Vec<Row> {
    let label = button_label(press);
    let item = Item::new(Target::AskServers, IconName::Infrastructure, label);
    group("command.group.server", vec![item])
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
