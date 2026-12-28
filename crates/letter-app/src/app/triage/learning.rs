//! How the servers of mailboxes sign what they checked. Until that is known no
//! sender counts as confirmed, so a real demand looks like a trap.

use chrono::{Local, Utc};
use letter_accounts::{Account, AccountId, AccountRepository, LearntResults, ResultServerSurvey};
use letter_mail::{FolderRole, MailScope};

use super::{Desk, Fault};

/// Messages of one inbox that are asked how their server signs.
const ASKED: usize = 300;

impl Desk {
    /// Learns from what was read of an account so far, and lets the mail that
    /// asks for the user be judged again when that makes a difference. Returns
    /// every account that knows more now: mailboxes of one server teach each
    /// other, so that the last of twelve does not wait for its own hundred.
    pub fn learn(
        &self,
        repository: &AccountRepository,
        id: &AccountId,
    ) -> Result<Vec<Account>, Fault> {
        let known = repository.list()?;
        let has_history = self.notes.note_reach(id, Utc::now())?;
        if has_history && self.notes.is_all_read(&known, Utc::now())? {
            let today = Local::now().date_naive();
            if let Err(error) = self.work.copy_now(today) {
                tracing::warn!(%error, "the first history has no copy yet");
            }
        }
        let mut learnt = Vec::new();
        let findings = self.findings(&known, id)?;
        // Noted first: a program that ends in between goes on at its next start.
        self.note_uncredited(findings.iter().map(|(id, _)| id))?;
        for (id, results) in findings {
            learnt.extend(repository.update(&id, |account| account.learn_results(results))?);
        }
        if !learnt.is_empty() {
            self.evidence.set_accounts(repository.list()?);
        }
        for account in &learnt {
            self.credit(&account.id)?;
        }
        if has_history && learnt.is_empty() {
            self.repair.doubt(id)?;
        }
        Ok(learnt)
    }

    /// What an account and others on its server can be taught now.
    fn findings(
        &self,
        known: &[Account],
        id: &AccountId,
    ) -> Result<Vec<(AccountId, LearntResults)>, Fault> {
        let Some(account) = known.iter().find(|it| it.id == *id && is_open(it)) else {
            return Ok(Vec::new());
        };
        let host = &account.imap.host;
        let neighbours: Vec<_> = known
            .iter()
            .filter(|other| other.imap.host.eq_ignore_ascii_case(host))
            .collect();
        let taught = neighbours.iter().find(|it| !it.result_servers.is_empty());
        let results = match taught {
            Some(taught) => Some(LearntResults {
                servers: taught.result_servers.clone(),
                writes_none: false,
            }),
            None => self.survey(&neighbours)?,
        };
        let Some(results) = results else {
            return Ok(Vec::new());
        };
        // That names are missing may have its reason in one mailbox alone.
        let is_meant =
            |other: &&Account| other.id == *id || (is_open(other) && !results.servers.is_empty());
        let taught = neighbours.into_iter().filter(is_meant);
        Ok(taught
            .map(|other| (other.id.clone(), results.clone()))
            .collect())
    }

    /// How the server of these mailboxes signs, once enough mail is here.
    fn survey(&self, accounts: &[&Account]) -> Result<Option<LearntResults>, Fault> {
        let mut survey = ResultServerSurvey::default();
        for account in accounts {
            let scope = MailScope::Role {
                account: Some(account.id.clone()),
                role: FolderRole::Inbox,
            };
            for row in self.store.list(&scope, ASKED)? {
                if row.outgoing {
                    continue;
                }
                survey.observe(&self.store.content(row.id)?.trace);
                if let Some(learnt) = survey.outcome() {
                    return Ok(Some(learnt));
                }
            }
        }
        Ok(None)
    }
}

/// Whether nothing was found out about its server yet.
fn is_open(account: &Account) -> bool {
    account.result_servers.is_empty() && !account.writes_no_results
}
