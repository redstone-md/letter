//! The rows of Unclear, folded as the page Now folds them.

use std::collections::{HashMap, HashSet};

use letter_attention::{Place, UnclearGroup};

use super::desk::Mail;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RowKey {
    Group(UnclearGroup),
    /// It stands alone.
    Mail(usize),
}

/// A group is one row until everything in it is decided, however old its first
/// mail is. That is how the program reads its board.
#[derive(Default)]
pub struct Board {
    rows: HashMap<RowKey, HashSet<usize>>,
    row_of: HashMap<usize, RowKey>,
}

impl Board {
    pub fn follow(&mut self, at: usize, mail: &Mail, is_open: bool) {
        if let Some(former) = self.row_of.remove(&at)
            && let Some(row) = self.rows.get_mut(&former)
        {
            row.remove(&at);
            if row.is_empty() {
                self.rows.remove(&former);
            }
        }
        if !is_open || mail.placement.place != Place::Unclear {
            return;
        }
        let key = match &mail.placement.group {
            Some(group) => RowKey::Group(group.clone()),
            None => RowKey::Mail(at),
        };
        self.rows.entry(key.clone()).or_default().insert(at);
        self.row_of.insert(at, key);
    }

    pub fn row_of(&self, at: usize) -> Option<&RowKey> {
        self.row_of.get(&at)
    }

    /// How many mails stand in the row of this one.
    pub fn size_of(&self, at: usize) -> usize {
        let row = self.row_of(at).and_then(|key| self.rows.get(key));
        row.map_or(0, HashSet::len)
    }

    /// All mails of the row of this one.
    pub fn row_mates(&self, at: usize) -> Vec<usize> {
        let row = self.row_of(at).and_then(|key| self.rows.get(key));
        row.into_iter().flatten().copied().collect()
    }

    /// Rows with a mail that came at this number or later.
    pub fn count_since(&self, first: usize) -> usize {
        let rows = self.rows.values();
        rows.filter(|row| row.iter().any(|at| *at >= first)).count()
    }

    /// The newest mail of the row that stands on top.
    pub fn top(&self, first: usize) -> Option<usize> {
        self.row_of.keys().copied().filter(|at| *at >= first).max()
    }
}
