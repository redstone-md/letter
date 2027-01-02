//! Everything that Letter does right now and that has an end: what the foot of
//! the sidebar says, and the panel above it in full.

mod check_round;
mod judging;
#[cfg(test)]
mod start_tests;
#[cfg(test)]
mod tests;

use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_mail::{AccountState, JobId, Progress};

pub use self::{check_round::CheckRound, judging::Judging};
use super::{Mailbox, Session};
use crate::{
    bulk::{Running, answered},
    translation::Translations,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Check,
    Judging,
    /// Older mail of a mailbox.
    History,
    Bulk(JobId),
    Update,
    Language,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    Going,
    /// Somebody was asked and does not answer.
    Silent,
    /// Goes on by itself then, or when the user says so.
    Paused(Option<DateTime<Utc>>),
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Work {
    pub kind: Kind,
    /// `None` is something that concerns no mailbox, or all of them.
    pub account: Option<AccountId>,
    pub done: u64,
    /// 0 while nobody knows it.
    pub total: u64,
    pub standing: Standing,
}

impl Work {
    fn new(kind: Kind, done: u64, total: u64) -> Self {
        Self {
            kind,
            account: None,
            done: done.min(total),
            total,
            standing: Standing::Going,
        }
    }

    fn of(self, account: &AccountId) -> Self {
        Self {
            account: Some(account.clone()),
            ..self
        }
    }

    fn standing(self, standing: Standing) -> Self {
        Self { standing, ..self }
    }

    pub fn left(&self) -> u64 {
        self.total - self.done
    }

    /// Whether it is this work, however far it was then.
    pub fn is_same(&self, other: &Self) -> bool {
        self.kind == other.kind && self.account == other.account
    }

    pub fn is_going(&self) -> bool {
        self.standing == Standing::Going
    }
}

/// All of it, in the order of the kinds and then of the accounts.
pub fn doing(session: &Session) -> Vec<Work> {
    let mailboxes = || {
        let accounts = session.accounts.iter();
        accounts.filter_map(|it| Some((&it.id, session.health.mailbox(&it.id)?)))
    };
    let check = check(session);
    let is_silent = session.check.is_silent();
    let standing_still = mailboxes().filter_map(|(id, mailbox)| {
        let standing = match mailbox.state {
            _ if session.check.waits_for(id) => is_silent.then_some(Standing::Silent)?,
            AccountState::NotRead { .. } => Standing::Failed,
            AccountState::Waiting { until, .. } => Standing::Paused(Some(until)),
            _ => return None,
        };
        Some(Work::new(Kind::Check, 0, 0).of(id).standing(standing))
    });
    let history = mailboxes().filter_map(|(id, _)| reading_old(session, id));
    let running = session.area::<Running>().into_iter();
    let bulk = running.flat_map(|running| {
        running.large().map(|job| {
            let tally = &job.job.tally;
            let (done, total) = (answered(tally).into(), tally.total.into());
            let work = Work::new(Kind::Bulk(job.job.id), done, total);
            if job.job.is_paused {
                work.standing(Standing::Paused(None))
            } else if running.halt_of(job).is_some() {
                work.standing(Standing::Failed)
            } else {
                work
            }
        })
    });
    let update = session.updates.offer.as_ref().and_then(|offer| {
        let download = session.updates.download.as_ref()?;
        Some(Work::new(Kind::Update, download.received, offer.size()))
    });
    let languages = session.area::<Translations>();
    let language = languages.and_then(|it| it.download.as_ref());
    let language = language.map(|it| Work::new(Kind::Language, it.received, it.total));
    check
        .into_iter()
        .chain(standing_still)
        .chain(judging(session))
        .chain(history)
        .chain(bulk)
        .chain(update)
        .chain(language)
        .collect()
}

/// Older mail of one mailbox, until all of it is here.
pub fn reading_old(session: &Session, id: &AccountId) -> Option<Work> {
    let mailbox = session.health.mailbox(id)?;
    let progress = unfinished(mailbox)?;
    let work = Work::new(Kind::History, progress.read, progress.total).of(id);
    Some(match mailbox.paused_until {
        Some(until) => work.standing(Standing::Paused(Some(until))),
        None => work,
    })
}

/// The one that the foot of the sidebar speaks of. What has a line at another
/// place already is not spoken of twice, and a server that does not answer
/// steps back behind what goes on.
///
/// Mail is judged while older mail is read, in many short turns. What is spoken
/// of already stays until it is over, or the line would change all the time.
pub fn headline(session: &Session, spoken: Option<Kind>) -> Option<Work> {
    let check = check(session);
    let silent = check.clone().filter(|work| !work.is_going());
    let history = all_history(session);
    let stays = spoken == Some(Kind::History);
    let (first, second) = match history {
        history @ Some(_) if stays => (history, None),
        history => (judging(session), history),
    };
    check.filter(Work::is_going).or(first).or(second).or(silent)
}

fn check(session: &Session) -> Option<Work> {
    let round = &session.check;
    let work = Work::new(Kind::Check, round.answered(), round.asked());
    let standing = if round.is_silent() {
        Standing::Silent
    } else {
        Standing::Going
    };
    (round.asked() > 0).then(|| work.standing(standing))
}

fn judging(session: &Session) -> Option<Work> {
    let Judging { left, total } = session.attention.judging;
    let work = Work::new(Kind::Judging, (total - left) as u64, total as u64);
    (left > 0).then_some(work)
}

/// Older mail of all mailboxes that are at it, together with those that are
/// through, or the sum would fall whenever one of them is.
fn all_history(session: &Session) -> Option<Work> {
    let mailboxes = session.health.mailboxes.values();
    let going = mailboxes.filter(|it| it.paused_until.is_none());
    let over = |it: &Mailbox| it.progress.filter(|progress| progress.is_over);
    let all: Vec<_> = going.filter_map(|it| unfinished(it).or(over(it))).collect();
    if all.iter().all(|progress| progress.is_over) {
        return None;
    }
    let is_known = all.iter().all(|it| it.is_over || it.total > 0);
    let sum = |part: fn(&Progress) -> u64| all.iter().map(part).sum::<u64>();
    let (done, total) = if is_known {
        (sum(|it| it.read), sum(|it| it.total))
    } else {
        (0, 0)
    };
    Some(Work::new(Kind::History, done, total))
}

/// How far old mail is, if the server answers and there is some left.
fn unfinished(mailbox: &Mailbox) -> Option<Progress> {
    let is_answering = matches!(
        mailbox.state,
        AccountState::Current | AccountState::CatchingUp { .. }
    );
    mailbox
        .progress
        .filter(|progress| is_answering && !progress.is_over)
}
