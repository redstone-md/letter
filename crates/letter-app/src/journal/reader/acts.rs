//! Jobs on the servers, and decisions.

use std::collections::BTreeSet;

use letter_attention::{DecidedBy, Decision, History, Ledger, Target};
use letter_core::MessageKey;
use letter_mail::{Job, JobLog, JobOrigin, JobState, MailChange};

use super::{ACTS, Extent, JournalReader};
use crate::{
    app::dispatch::OPENED,
    bulk::{change_name, tally_words},
    journal::{
        entry::{By, Entry, Fate, Inside, Name, Row, UNDO, WayBack},
        words::{act_name, decision_note, names, undo_name, unnamed_target},
    },
    shared::plural::plural,
};

/// Decisions with less than this between them were one act on several mails.
const TOGETHER: chrono::TimeDelta = chrono::TimeDelta::seconds(3);

impl JournalReader {
    /// Also whether there were more than fit.
    pub(super) fn jobs(&self, extent: &Extent) -> anyhow::Result<(Vec<Entry>, bool)> {
        let jobs = JobLog::jobs(self.work.as_ref(), extent.since(), ACTS)?;
        let is_cut = jobs.len() == ACTS;
        let mut entries = Vec::new();
        for job in jobs.into_iter().filter(|job| job.reason != OPENED) {
            entries.push(self.job(job)?);
        }
        Ok((Self::held(extent, entries), is_cut))
    }

    fn job(&self, job: Job) -> anyhow::Result<Entry> {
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
        let title = change_name(&job.change, &self.folders);
        let fate = match (&job.change, job.state) {
            (_, JobState::Cancelled) => Fate::TakenBack,
            _ if job.undone_by.is_some() => Fate::TakenBack,
            _ if job.undo_of.is_some() => Fate::Settled,
            (MailChange::Delete, _) => Fate::Final,
            _ => Fate::of(WayBack::Job(job.id), job.at, self.now),
        };
        let tally = job.tally;
        let is_over = matches!(job.state, JobState::Done);
        Ok(Entry {
            name: Name::Job(job.id),
            by: match job.origin {
                JobOrigin::You => By::You,
                JobOrigin::Letter | JobOrigin::Filter => By::Letter,
                JobOrigin::Module | JobOrigin::Program => By::Programs,
            },
            at: job.at,
            is_day: false,
            title: if job.undo_of.is_some() {
                undo_name(&title)
            } else {
                title
            },
            count: if is_over {
                tally_words(&tally)
            } else {
                plural("list.of_mail", tally.total.into())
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
            has_trouble: tally.refused + tally.elsewhere + tally.ambiguous > 0,
            mails: tally.total.into(),
        })
    }

    pub(super) fn decisions(&self, extent: &Extent) -> anyhow::Result<Vec<Entry>> {
        let since = extent.since();
        let decisions = self.work.journal(ACTS)?.into_iter();
        let decisions: Vec<_> = decisions
            .take_while(|decision| decision.at >= since)
            .collect();
        let together = decisions.chunk_by(|newer, older| {
            newer.content.act == older.content.act
                && newer.content.by == older.content.by
                && newer.undone_at.is_some() == older.undone_at.is_some()
                && newer.at - older.at < TOGETHER
        });
        let entries = together.map(|group| self.decided(group));
        let entries = entries.collect::<anyhow::Result<Vec<_>>>()?;
        Ok(Self::held(
            extent,
            entries.into_iter().flatten().collect::<Vec<_>>(),
        ))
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
        let detail = match rows.as_slice() {
            [row] => row.subject.clone(),
            _ => {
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
            count: if rows.len() == 1 {
                rows[0].who.clone()
            } else {
                plural("journal.decisions", rows.len() as u64)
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
            (None, None) => (String::new(), unnamed_target(target)),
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
