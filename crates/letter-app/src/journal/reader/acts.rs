//! Jobs on the servers, and decisions.

use std::collections::BTreeSet;

use letter_attention::{DecidedBy, Decision, History, Ledger, Target};
use letter_core::MessageKey;
use letter_mail::{Job, JobLog, JobOrigin, JobState, JobTally, MailChange};

use super::{ACTS, Extent, JournalReader};
use crate::{
    app::{
        dispatch::{OPENED, is_decided},
        groups::names_of_lists,
        triage::WINDOW,
    },
    bulk::{job_name, progress_words, tally_words},
    journal::{
        entry::{By, Entry, Fate, Inside, Name, Row, UNDO, WayBack},
        words::{act_name, decision_note, names, unnamed_target},
    },
    shared::plural::plural,
};

/// Decisions with less than this between them were one act on several mails.
const TOGETHER: chrono::TimeDelta = chrono::TimeDelta::seconds(3);

fn has_trouble(tally: &JobTally) -> bool {
    tally.refused + tally.elsewhere + tally.ambiguous > 0
}

impl JournalReader {
    /// Also whether there were more than fit.
    pub(super) fn jobs(&self, extent: &Extent) -> anyhow::Result<(Vec<Entry>, bool)> {
        let jobs = JobLog::jobs(self.work.as_ref(), extent.since(), ACTS)?;
        let is_cut = jobs.len() == ACTS;
        let mut entries = Vec::new();
        for job in jobs.into_iter().filter(|job| job.reason != OPENED) {
            let is_told = self.follows_decision(&job)?;
            // The decision stands in the journal, with the way back of both.
            if !is_told || has_trouble(&job.tally) {
                entries.push(self.job(job, is_told)?);
            }
        }
        Ok((Self::held(extent, entries), is_cut))
    }

    /// Whether a job, or the one it takes back, only carries out a decision.
    fn follows_decision(&self, job: &Job) -> anyhow::Result<bool> {
        let first = job.undo_of.map(|id| self.work.job(id)).transpose()?;
        let first = first.flatten();
        Ok(is_decided(&first.as_ref().unwrap_or(job).reason))
    }

    fn job(&self, job: Job, follows_decision: bool) -> anyhow::Result<Entry> {
        let accounts = self.work.job_accounts(job.id)?;
        let mut detail = String::new();
        if job.tally.total == 1 {
            let steps = JobLog::steps(self.work.as_ref(), job.id)?;
            let mut items = steps.into_iter().flat_map(|step| step.content.items);
            if let Some(item) = items.next() {
                let mail = self.mail(&item.key)?;
                detail = mail.map_or_else(String::new, |mail| mail.subject);
            }
        }
        let title = job_name(&job, &self.folders);
        let fate = match (&job.change, job.state) {
            (_, JobState::Cancelled) => Fate::TakenBack,
            _ if job.undone_by.is_some() => Fate::TakenBack,
            _ if job.undo_of.is_some() => Fate::Settled,
            _ if follows_decision => Fate::Settled,
            (MailChange::Delete, JobState::Waiting | JobState::Running) => {
                Fate::Open(WayBack::Deletion(job.id), None)
            }
            (MailChange::Delete, _) => Fate::Final,
            _ => Fate::of(WayBack::Job(job.id), job.at, self.now),
        };
        let tally = job.tally;
        Ok(Entry {
            name: Name::Job(job.id),
            by: match job.origin {
                JobOrigin::You => By::You,
                JobOrigin::Letter | JobOrigin::Filter => By::Letter,
                JobOrigin::Module | JobOrigin::Program => By::Programs,
            },
            at: job.at,
            is_day: false,
            title,
            count: match job.state {
                JobState::Done => tally_words(&tally),
                JobState::Waiting | JobState::Running => progress_words(&tally),
                JobState::Cancelled => plural("list.of_mail", tally.total.into()),
            },
            detail,
            accounts: accounts.into_iter().map(|(account, _)| account).collect(),
            inside: if self.now < job.at + UNDO {
                Inside::Job(job.id)
            } else {
                Inside::Nothing
            },
            fate,
            // An undo on the way calls the rest off, which is no trouble.
            has_trouble: has_trouble(&tally),
            mails: tally.total.into(),
        })
    }

    /// Also whether there were more than fit.
    pub(super) fn decisions(&self, extent: &Extent) -> anyhow::Result<(Vec<Entry>, bool)> {
        let since = extent.since();
        let decisions = self.work.journal(ACTS)?.into_iter();
        let decisions: Vec<_> = decisions
            .take_while(|decision| decision.at >= since)
            .collect();
        let is_cut = decisions.len() == ACTS;
        let together = decisions.chunk_by(|newer, older| {
            newer.content.act == older.content.act
                && newer.content.by == older.content.by
                && newer.undone_at.is_some() == older.undone_at.is_some()
                && newer.at - older.at < TOGETHER
        });
        let entries = together.map(|group| self.decided(group));
        let entries = entries.collect::<anyhow::Result<Vec<_>>>()?;
        let entries = entries.into_iter().flatten().collect();
        Ok((Self::held(extent, entries), is_cut))
    }

    /// One entry for what was decided at once, the newest first.
    fn decided(&self, group: &[Decision]) -> anyhow::Result<Option<Entry>> {
        let Some(first) = group.first() else {
            return Ok(None);
        };
        let mut rows = Vec::new();
        let mut accounts = Vec::new();
        for decision in group {
            let (row, account) = self.decision_row(decision)?;
            rows.push(row);
            accounts.extend(account);
        }
        accounts.sort_unstable();
        accounts.dedup();
        let is_yours = first.content.by == DecidedBy::You;
        let ids: Vec<_> = group.iter().map(|decision| decision.id).collect();
        let fate = match first.undone_at {
            Some(_) => Fate::TakenBack,
            None if is_yours => Fate::of(WayBack::Decisions(ids), first.at, self.now),
            None => Fate::Settled,
        };
        // Spam also teaches a rule for the text, which is not one more mail.
        let is_mail = |decision: &Decision| matches!(decision.content.target, Target::Mail(_));
        let decided = group.iter().zip(&rows);
        let decided: Vec<_> = decided.filter(|(it, _)| is_mail(it)).collect();
        let single = match (rows.as_slice(), decided.as_slice()) {
            ([row], _) => Some(row),
            (_, [(_, row)]) => Some(*row),
            _ => None,
        };
        let detail = match single {
            Some(row) => row.subject.clone(),
            None => {
                let who: BTreeSet<_> = rows.iter().map(|row| row.who.as_str()).collect();
                names(who.into_iter().filter(|who| !who.is_empty()))
            }
        };
        let mails: Vec<_> = rows.iter().filter_map(|row| row.mail).collect();
        Ok(Some(Entry {
            name: Name::Decisions(first.id),
            by: if is_yours { By::You } else { By::Letter },
            at: first.at,
            is_day: false,
            title: act_name(first.content.act),
            count: match single {
                Some(row) => row.who.clone(),
                None if decided.is_empty() => plural("journal.decisions", rows.len() as u64),
                None => plural("list.of_mail", decided.len() as u64),
            },
            detail,
            accounts,
            inside: if rows.len() > 1 {
                Inside::Decisions(rows.into())
            } else if mails.is_empty() {
                Inside::Nothing
            } else {
                Inside::Mails(mails.into())
            },
            fate,
            has_trouble: false,
            mails: group.len() as u64,
        }))
    }

    /// The name that the user knows a newsletter by. Its target is an address.
    fn name_of(&self, target: &Target) -> anyhow::Result<String> {
        let Target::Newsletter(list) = target else {
            return Ok(String::new());
        };
        if *target == Target::every_newsletter() {
            return Ok(String::new());
        }
        let known = match self.newsletters.get() {
            Some(known) => known,
            None => {
                let named = names_of_lists(&self.store, self.now - WINDOW)?;
                self.newsletters.get_or_init(|| named)
            }
        };
        Ok(known.get(list).cloned().unwrap_or_default())
    }

    fn decision_row(
        &self,
        decision: &Decision,
    ) -> anyhow::Result<(Row, Option<letter_accounts::AccountId>)> {
        let target = &decision.content.target;
        let case = match target {
            Target::Case(id) => self.work.case(*id)?,
            _ => None,
        };
        let key: Option<MessageKey> = match target {
            Target::Mail(key) => Some(key.clone()),
            Target::Case(_) => case.as_ref().and_then(|case| case.messages.last().cloned()),
            Target::Text(_) => {
                let reached = self.work.messages_of(target, None, 1)?;
                reached.and_then(|keys| keys.into_iter().next())
            }
            _ => None,
        };
        let mail = match &key {
            Some(key) => self.mail(key)?,
            None => None,
        };
        let account = mail.as_ref().map(|mail| mail.account.clone());
        let account = account.or_else(|| case.as_ref().map(|case| case.content.account.clone()));
        let (who, subject) = match (&case, &mail) {
            (Some(case), _) => (case.content.who.clone(), case.content.title.clone()),
            (None, Some(mail)) => (mail.from.display_name().to_owned(), mail.subject.clone()),
            (None, None) => (self.name_of(target)?, unnamed_target(target)),
        };
        let is_open = decision.content.by == DecidedBy::You
            && decision.undone_at.is_none()
            && self.now < decision.at + UNDO;
        let row = Row {
            mail: mail.map(|mail| mail.id),
            who,
            subject,
            note: decision_note(target),
            decision: is_open.then_some(decision.id),
            is_trouble: false,
        };
        Ok((row, account))
    }
}
