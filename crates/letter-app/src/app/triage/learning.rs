//! How the servers of mailboxes sign what they checked. Until that is known no
//! sender counts as confirmed, so a real demand looks like a trap.

use chrono::{Local, Utc};
use letter_accounts::{Account, AccountId, AccountRepository, LearntResults, ResultServerSurvey};
use letter_mail::{FolderRole, MailScope};

use super::{Desk, Fault};

/// Messages of one inbox that are asked how their server signs.
const ASKED: usize = 300;
/// Fewer messages of a mailbox say nothing against the names of a neighbour.
const FEW: u32 = 10;

/// What a mailbox can be taught.
struct Finding {
    account: AccountId,
    results: LearntResults,
    /// Its own mail says so.
    is_own: bool,
    /// Nobody knew it before.
    is_news: bool,
}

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
        let news = findings.iter().filter(|finding| finding.is_news);
        self.note_uncredited(news.map(|finding| &finding.account))?;
        for finding in findings {
            let changed = repository.update(&finding.account, |account| {
                account.learn_results(finding.results);
                account.results_are_own = finding.is_own;
            })?;
            learnt.extend(changed.filter(|_| finding.is_news));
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

    /// What an account and others on its server can be taught now. Its own mail
    /// counts more than that of a neighbour: one server may take the mail of
    /// two domains under two names.
    fn findings(&self, known: &[Account], id: &AccountId) -> Result<Vec<Finding>, Fault> {
        let Some(account) = known.iter().find(|it| it.id == *id && !it.results_are_own) else {
            return Ok(Vec::new());
        };
        let own = self.survey(&[account])?;
        let is_settled = !is_open(account) && !contradicts(&own, &account.result_servers);
        let proven = match own.outcome() {
            // The names hold, even where a few mails do not carry them.
            Some(_) if is_settled => Some(known_of(account)),
            proven => proven,
        };
        let neighbours: Vec<_> = known
            .iter()
            .filter(|other| other.imap.is_same_server(&account.imap))
            .collect();
        let is_own = proven.is_some();
        let results = match proven {
            Some(results) => results,
            None if is_open(account) => match self.told_by_neighbours(&own, &neighbours)? {
                Some(results) => results,
                None => return Ok(Vec::new()),
            },
            None => return Ok(Vec::new()),
        };
        let mut findings = vec![Finding {
            account: id.clone(),
            is_news: results != known_of(account),
            results: results.clone(),
            is_own,
        }];
        // That names are missing may have its reason in one mailbox alone.
        let others = neighbours
            .into_iter()
            .filter(|other| other.id != *id && is_open(other) && !results.servers.is_empty());
        for other in others {
            if !contradicts(&self.survey(&[other])?, &results.servers) {
                findings.push(Finding {
                    account: other.id.clone(),
                    results: results.clone(),
                    is_own: false,
                    is_news: true,
                });
            }
        }
        Ok(findings)
    }

    /// What the mailboxes of one server know together, unless `own`, the mail
    /// of one of them, speaks against it.
    fn told_by_neighbours(
        &self,
        own: &ResultServerSurvey,
        neighbours: &[&Account],
    ) -> Result<Option<LearntResults>, Fault> {
        let mut taught = neighbours.iter().filter(|it| !it.result_servers.is_empty());
        if let Some(taught) = taught.find(|it| !contradicts(own, &it.result_servers)) {
            return Ok(Some(known_of(taught)));
        }
        let together = self.survey(neighbours)?;
        // Several names of which none is regular are those of several servers.
        let is_mixed = !together.seen().1.is_empty();
        let results = together.outcome().filter(|results| {
            if results.servers.is_empty() {
                !is_mixed
            } else {
                !contradicts(own, &results.servers)
            }
        });
        Ok(results)
    }

    /// How the server of these mailboxes signs their newest mail.
    fn survey(&self, accounts: &[&Account]) -> Result<ResultServerSurvey, Fault> {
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
                if survey.outcome().is_some() {
                    return Ok(survey);
                }
            }
        }
        Ok(survey)
    }
}

/// Whether a mailbox shows so far that these are not the names of its server.
fn contradicts(survey: &ResultServerSurvey, names: &[String]) -> bool {
    let (messages, seen) = survey.seen();
    let is_among = |(name, count): &&(String, u32)| names.contains(name) && count * 2 >= messages;
    messages >= FEW && !seen.iter().any(|it| is_among(&it))
}

fn known_of(account: &Account) -> LearntResults {
    LearntResults {
        servers: account.result_servers.clone(),
        writes_none: account.writes_no_results,
    }
}

/// Whether nothing was found out about its server yet.
fn is_open(account: &Account) -> bool {
    account.result_servers.is_empty() && !account.writes_no_results
}
