//! What Letter does, in two short lines: what it is, and how far.

use letter_accounts::AccountId;
use rust_i18n::t;

use crate::{
    accounts::{failure_words, short_address, state_words, summary},
    bulk::{Running, hindrance, job_name, progress_words},
    session::{
        Session,
        doing::{Kind, Standing, Work},
    },
    shared::{
        dates::DateLabel,
        plural::{capitalized, grouped, plural},
        size::size,
    },
    updates::update_words,
};

pub struct Said {
    pub what: String,
    /// How far it is, or why it does not go on.
    pub more: Option<String>,
}

impl Said {
    fn new(what: impl Into<String>, more: impl Into<Option<String>>) -> Self {
        Self {
            what: what.into(),
            more: more.into(),
        }
    }

    /// Both in one line.
    pub fn whole(&self) -> String {
        let more = self.more.iter().map(String::as_str);
        let parts: Vec<_> = [self.what.as_str()].into_iter().chain(more).collect();
        parts.join(", ")
    }
}

pub fn words_of(session: &Session, work: &Work) -> Said {
    let account = work.account.as_ref();
    match work.kind {
        Kind::Check => match account {
            Some(account) => standstill(session, account, work.standing),
            None => Said::new(
                plural("sidebar.syncing", work.total),
                if work.standing == Standing::Silent {
                    no_answer()
                } else {
                    t!(
                        "bulk.of",
                        count = grouped(work.done),
                        all = grouped(work.total)
                    )
                    .into_owned()
                },
            ),
        },
        Kind::Judging => Said::new(t!("status.judging"), plural("status.missing", work.left())),
        Kind::History => Said::new(
            t!("status.reading_old"),
            match work.standing {
                Standing::Paused(Some(until)) => {
                    let time = DateLabel::new(until).moment();
                    Some(capitalized(&t!("health.paused", time = time)))
                }
                _ => (work.total > 0).then(|| plural("status.missing", work.left())),
            },
        ),
        Kind::Bulk(id) => {
            let running = session.area::<Running>();
            let job = running.and_then(|running| Some((running, running.job(id)?)));
            let Some((running, job)) = job else {
                return Said::new("", None);
            };
            let far = progress_words(&job.job.tally);
            Said::new(
                job_name(&job.job, &session.mail.folders),
                hindrance(session, running, job).unwrap_or(far),
            )
        }
        Kind::Update => Said::new(update_words(session).unwrap_or_default(), None),
        Kind::Language => Said::new(
            t!(
                "translation.loading",
                received = size(work.done),
                size = size(work.total)
            ),
            None,
        ),
    }
}

/// How work ended that was still going on when `last` was said.
pub fn words_after(session: &Session, work: &Work, last: &Said) -> Said {
    match (work.kind, &work.account) {
        (_, Some(account)) => standstill(session, account, Standing::Going),
        (Kind::Check | Kind::Judging | Kind::History, None) => {
            let over = Work {
                done: work.total,
                standing: Standing::Going,
                ..work.clone()
            };
            words_of(session, &over)
        }
        (Kind::Bulk(_), None) => Said::new(last.what.clone(), None),
        (Kind::Update, None) => words_of(session, work),
        (Kind::Language, None) => Said::new(t!("translation.settings.title"), None),
    }
}

/// A mailbox that somebody waits for, or that is not read.
fn standstill(session: &Session, account: &AccountId, standing: Standing) -> Said {
    let address = session.account(account);
    let address = address.map(|it| short_address(it, &session.accounts));
    if standing == Standing::Silent {
        // The button beside it leaves little room for the larger line.
        return Said::new(address.unwrap_or_default(), no_answer());
    }
    let Some(mailbox) = session.health.mailbox(account) else {
        return Said::new(summary(session), None);
    };
    let state = capitalized(&state_words(mailbox));
    let reasons = failure_words(mailbox, session.account(account));
    if reasons.is_empty() {
        return Said::new(state, address);
    }
    Said::new(capitalized(&reasons.join(", ")), state)
}

fn no_answer() -> String {
    capitalized(&t!("dry_run.not_read.no_answer"))
}
