//! Collects messages that one command can serve.

use std::collections::HashMap;

use letter_accounts::AccountId;

use crate::{
    domain::job::{ItemOutcome, NewStep, StepAction, StepItem},
    infrastructure::storage::Standing,
};

/// One message with the command that it needs.
pub(super) struct Move {
    pub from: Standing,
    pub action: StepAction,
    pub outcome: ItemOutcome,
    pub labels: Vec<String>,
}

#[derive(Default)]
pub(super) struct Groups {
    pub steps: Vec<NewStep>,
    /// The step of a folder and an action that has room left.
    open: HashMap<(AccountId, String, u32, StepAction), usize>,
}

impl Groups {
    pub fn add(&mut self, message: Move) {
        let Move {
            from,
            action,
            outcome,
            labels,
        } = message;
        let item = StepItem {
            uid: from.uid,
            was_seen: from.seen,
            was_flagged: from.flagged,
            labels_before: labels,
            uid_after: None,
            outcome,
            build: None,
            key: from.key,
        };
        self.put(from.folder_name, from.uid_validity, action, item);
    }

    pub fn put(&mut self, folder: String, uid_validity: u32, action: StepAction, item: StepItem) {
        let account = item.key.account().clone();
        let group = (account, folder, uid_validity, action);
        if let Some(open) = self.open.get(&group).copied()
            && self.steps[open].items.len() < NewStep::LARGEST
        {
            self.steps[open].items.push(item);
            return;
        }
        let (account, folder, _, action) = group.clone();
        self.open.insert(group, self.steps.len());
        self.steps.push(NewStep {
            account,
            folder,
            uid_validity,
            action,
            items: vec![item],
        });
    }
}
