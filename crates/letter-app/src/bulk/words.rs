//! Acts on many mails in words.

use letter_mail::{FolderRole, Job, JobTally, MailChange, MailFolder};
use rust_i18n::t;

use super::act::BulkAct;
use crate::{
    app::{dispatch::Returned, triage::Command},
    shared::{
        dates::DateLabel,
        plural::{capitalized, grouped, plural},
    },
};

/// The name of the texts about a change, below `bulk`.
fn topic(change: &MailChange) -> &'static str {
    match change {
        MailChange::Seen(true) => "seen",
        MailChange::Seen(false) => "unseen",
        MailChange::Flagged(true) => "starred",
        MailChange::Flagged(false) => "unstarred",
        MailChange::Move(FolderRole::Archive) => "archive",
        MailChange::Move(FolderRole::Trash) => "trash",
        MailChange::Move(_) | MailChange::MoveTo(_) => "move",
        MailChange::Delete => "erase",
    }
}

fn topic_of_command(command: &Command) -> &'static str {
    match command {
        Command::Done | Command::NotACase => "done",
        Command::Later(_) => "later",
        Command::NeedsMe | Command::AlwaysForward | Command::ChangeDate(_) => "needs_me",
        Command::StayVisible => "visible",
        Command::Spam => "spam",
        Command::NotSpam => "not_spam",
    }
}

impl BulkAct {
    pub(super) fn topic(&self) -> &'static str {
        match self {
            Self::Change { change, .. } => topic(change),
            Self::Decide(command) => topic_of_command(command),
        }
    }

    fn folder(&self) -> String {
        match self {
            Self::Change {
                folder: Some(name), ..
            } => name.clone(),
            Self::Change {
                change: MailChange::Move(role),
                ..
            } => t!(format!("folder.{}", role.as_str())).into_owned(),
            _ => String::new(),
        }
    }

    /// The word on the button and at the head of the plan: `Archive`.
    pub fn verb(&self) -> String {
        t!(
            format!("bulk.verb.{}", self.topic()),
            folder = self.folder()
        )
        .into_owned()
    }

    /// `Archived: 12 mails`
    pub fn done(&self, count: u64) -> String {
        let count = plural("list.of_mail", count);
        if let Self::Decide(Command::Later(wait)) = self {
            let date = DateLabel::new(wait.until).return_words();
            return t!("bulk.done.later", count = count, date = date).into_owned();
        }
        let key = format!("bulk.done.{}", self.topic());
        t!(key, count = count, folder = self.folder()).into_owned()
    }

    /// What came back when it was taken back: `Unread again: 12 mails`
    pub fn undone(&self, count: u64) -> String {
        let count = plural("list.of_mail", count);
        t!(format!("bulk.undone.{}", self.topic()), count = count).into_owned()
    }

    /// The same for what its undo really found. Mail that was deleted for ever
    /// meanwhile is not said to be back.
    pub fn returned(&self, returned: Returned) -> String {
        let back = (returned.back > 0).then(|| self.undone(returned.back));
        let erased = (returned.erased > 0)
            .then(|| capitalized(&plural("bulk.erased_since", returned.erased)));
        let words: Vec<_> = back.into_iter().chain(erased).collect();
        if words.is_empty() {
            return t!("bulk.nothing_back").into_owned();
        }
        words.join(". ")
    }

    /// What the servers do, and what they do not.
    pub(super) fn effect(&self) -> String {
        t!(
            format!("bulk.effect.{}", self.topic()),
            folder = self.folder()
        )
        .into_owned()
    }

    /// How long and how exactly it can be taken back.
    pub(super) fn way_back(&self) -> String {
        let key = match self {
            Self::Decide(_) => "bulk.way_back.decided",
            Self::Change { change, .. } => match change {
                MailChange::Delete => "bulk.way_back.erase",
                MailChange::Move(FolderRole::Trash) => "bulk.way_back.trash",
                _ => "bulk.way_back.exact",
            },
        };
        t!(key).into_owned()
    }
}

/// What a job did to its mails: `Moved to Bills`. An undo is named after what
/// it took back.
pub fn job_name(job: &Job, folders: &[MailFolder]) -> String {
    let change = &job.change;
    let folder = match change {
        MailChange::Move(role) => t!(format!("folder.{}", role.as_str())).into_owned(),
        MailChange::MoveTo(name) => {
            let mut folders = folders.iter();
            let known = folders.find(|folder| folder.remote_name == *name);
            known.map_or_else(|| name.clone(), |folder| folder.display_name.clone())
        }
        _ => String::new(),
    };
    let kind = if job.undo_of.is_some() {
        "job_undone"
    } else {
        "job"
    };
    let key = format!("bulk.{kind}.{}", topic(change));
    t!(key, folder = folder).into_owned()
}

/// What the servers made of a job: `36 988 of 37 000, 12 refused`. An undo that
/// left something alone says so.
pub fn tally_words(tally: &JobTally) -> String {
    let (done, total) = (grouped(tally.done.into()), grouped(tally.total.into()));
    let mut words = vec![if tally.done == tally.total {
        plural("list.of_mail", tally.total.into())
    } else {
        t!("bulk.tally.of", done = done, total = total).into_owned()
    }];
    for (key, count) in [
        ("bulk.tally.refused", tally.refused),
        ("bulk.tally.elsewhere", tally.elsewhere),
        ("bulk.tally.ambiguous", tally.ambiguous),
    ] {
        if count > 0 {
            words.push(plural(key, count.into()));
        }
    }
    words.join(", ")
}

/// How far the servers are: `12 000 of 37 000 on the server`.
pub fn progress_words(tally: &JobTally) -> String {
    let (done, all) = (answered(tally).into(), tally.total.into());
    t!("bulk.on_server", done = grouped(done), all = grouped(all)).into_owned()
}

/// How many messages of a job the servers have answered about.
pub(super) fn answered(tally: &JobTally) -> u32 {
    tally.done + tally.refused + tally.elsewhere + tally.ambiguous
}
