//! What becomes of the cases of an account that is deleted.

use letter_attention::{CaseId, CaseState};
use letter_core::{AccountId, PortError};
use rusqlite::Connection;

use super::{cases::Cases, columns::Word};
use crate::{error::WorkError, store::WorkStore};

/// Cases that hold mail of one account and of no other.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AccountCases {
    /// In Needs me or in Later.
    pub open: usize,
    pub done: usize,
}

impl WorkStore {
    /// How many cases the question names when an account is deleted. To keep
    /// them, nothing has to be done: they stand on their own.
    pub fn cases_of_account(&self, account: &AccountId) -> Result<AccountCases, PortError> {
        self.read(|work| {
            let mut cases = AccountCases::default();
            for (_, state) in only_of(work, account)? {
                match state {
                    CaseState::Done => cases.done += 1,
                    CaseState::NeedsMe | CaseState::Later => cases.open += 1,
                }
            }
            Ok(cases)
        })
    }

    /// Removes the cases that `cases_of_account` counts, with their dates to
    /// come back and their alerts, and returns how many there were. There is no
    /// way back.
    pub fn remove_cases_of_account(&self, account: &AccountId) -> Result<usize, PortError> {
        self.write(|work| {
            let cases = only_of(work, account)?;
            for (id, _) in &cases {
                Cases(work).remove(*id)?;
            }
            Ok(cases.len())
        })
    }
}

/// A case with mail of two accounts still belongs to the other one.
fn only_of(work: &Connection, account: &AccountId) -> Result<Vec<(CaseId, CaseState)>, WorkError> {
    let mut statement = work.prepare_cached(
        "SELECT id, state FROM cases WHERE account = ?1 AND NOT EXISTS (
             SELECT 1 FROM case_messages WHERE case_id = cases.id
             AND substr(message, -length(?1) - 1) <> '|' || ?1)",
    )?;
    let cases = statement.query_map([account.as_str()], |row| {
        let Word(state) = row.get(1)?;
        Ok((CaseId(row.get(0)?), state))
    })?;
    Ok(cases.collect::<Result<_, _>>()?)
}
