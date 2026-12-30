//! One line below the command field, and what Enter does with it.

use letter_accounts::AccountId;
use letter_mail::{Address, MailScope, MessageId, MessageSummary};
use rust_i18n::t;

use super::{
    commands::Command,
    finder::{FileHit, Out, PersonHit},
};
use crate::{
    session::Session,
    shared::{
        dates::DateLabel,
        plural::{grouped, plural},
        ui::IconName,
    },
};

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
    AskServers,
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
            (Self::AllMail, Self::AllMail) | (Self::AskServers, Self::AskServers) => true,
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
    /// It lies in the spam or the trash. Enter never means it by itself.
    pub is_out: bool,
}

impl Item {
    pub fn new(target: Target, symbol: IconName, title: impl Into<String>) -> Self {
        Self {
            target,
            symbol,
            title: title.into(),
            note: String::new(),
            account: None,
            end: String::new(),
            hindrance: None,
            is_unread: false,
            is_out: false,
        }
    }

    pub fn command(command: &'static Command, session: &Session) -> Self {
        Self {
            hindrance: (command.hindrance)(session),
            ..Self::new(Target::Run(command), command.symbol, command.label())
        }
    }

    pub fn mail(mail: &MessageSummary) -> Self {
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

    /// Says that it lies in the spam or the trash.
    pub fn thrown_out(self, out: Option<Out>) -> Self {
        let Some(out) = out else {
            return self;
        };
        let (symbol, word) = match out {
            Out::Spam => (IconName::Spam, t!("place.spam")),
            Out::Trash => (IconName::Trash, t!("folder.trash")),
        };
        Self {
            symbol,
            note: format!("{word} · {}", self.note),
            is_unread: false,
            is_out: true,
            ..self
        }
    }

    pub fn file(hit: &FileHit) -> Self {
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

    pub fn person(hit: &PersonHit) -> Self {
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
