//! Lays out the steps of a job from the messages it is about.

use std::collections::{HashMap, HashSet};

use letter_accounts::AccountId;
use letter_core::MessageKey;

use super::groups::{Groups, Move};
use crate::{
    application::locating::new_folder_name,
    domain::{
        error::MailError,
        folder::{FolderId, FolderRole},
        job::{Flag, ItemOutcome, MailChange, NewStep, StepAction},
        message::MessageId,
    },
    infrastructure::{
        imap::INBOX,
        storage::{MailStore, Standing},
    },
};

/// The steps of a job, and what they do not say themselves.
#[derive(Debug, Default)]
pub(super) struct Plan {
    pub steps: Vec<NewStep>,
    /// Where messages stand in the inbox of Gmail when the step names another
    /// folder that has them.
    pub inboxes: HashMap<MessageKey, (FolderId, u32)>,
}

pub(super) struct Planner<'a> {
    store: &'a MailStore,
    change: &'a MailChange,
    targets: HashMap<AccountId, String>,
    plan: Plan,
}

impl<'a> Planner<'a> {
    pub fn new(store: &'a MailStore, change: &'a MailChange) -> Self {
        Self {
            store,
            change,
            targets: HashMap::new(),
            plan: Plan::default(),
        }
    }

    pub fn plan(mut self, ids: &[MessageId]) -> Result<Plan, MailError> {
        let mut messages = self.store.standings(ids)?;
        // At Gmail, one change of a message is a change of all its copies.
        // The copy in the inbox knows best what the user sees.
        messages.sort_by_key(|message| message.role != FolderRole::Inbox);
        let mut named = HashSet::new();
        messages.retain(|message| {
            message.key.gmail_id().is_none() || named.insert(message.key.clone())
        });
        let mut groups = Groups::default();
        for message in messages {
            let step = match self.change {
                MailChange::Seen(on) => mark(message, Flag::Seen, *on),
                MailChange::Flagged(on) => mark(message, Flag::Flagged, *on),
                MailChange::Move(FolderRole::Archive) if message.key.gmail_id().is_some() => {
                    self.archive_label(message)?
                }
                MailChange::Move(_) | MailChange::MoveTo(_) => {
                    let to = self.target(&message.key)?;
                    self.to_folder(message, to)?
                }
                MailChange::Delete => delete(message)?,
            };
            groups.add(step);
        }
        self.plan.steps = groups.steps;
        Ok(self.plan)
    }

    /// The folder that messages of this account go to. A new one gets its name
    /// here and is made on the server when the first message goes there.
    fn target(&mut self, key: &MessageKey) -> Result<String, MailError> {
        let account = key.account();
        if let Some(known) = self.targets.get(account) {
            return Ok(known.clone());
        }
        let name = match self.change {
            MailChange::MoveTo(name) => {
                let folder = self.store.folder_named(account, name)?;
                folder.ok_or_else(|| MailError::UnknownFolder(name.clone()))?;
                name.clone()
            }
            MailChange::Move(role) => match self.store.folder_with_role(account, *role) {
                Ok(folder) => folder.remote_name,
                Err(MailError::FolderNotFound(_)) => {
                    let name = new_folder_name(self.store, account, *role)?;
                    self.store
                        .save_folder(account, &name, role.default_name(), *role)?;
                    name
                }
                Err(error) => return Err(error),
            },
            MailChange::Seen(_) | MailChange::Flagged(_) | MailChange::Delete => String::new(),
        };
        self.targets.insert(account.clone(), name.clone());
        Ok(name)
    }

    fn to_folder(&self, message: Standing, to: String) -> Result<Move, MailError> {
        let outcome = if message.folder_name == to {
            ItemOutcome::Unchanged
        } else {
            here_only(&message)
        };
        let goes_out_of_sight = self
            .store
            .folder_named(message.key.account(), &to)?
            .is_some_and(|(_, role)| takes_labels_off(role));
        // Nothing is taken out of All Mail, because that may delete it.
        let is_labelled = message.key.gmail_id().is_some()
            && is_all_mail(&message.folder_name, message.role)
            && !goes_out_of_sight
            && outcome == ItemOutcome::Waiting;
        let labels = if goes_out_of_sight && message.key.gmail_id().is_some() {
            self.labels_beside(&message)?
        } else {
            Vec::new()
        };
        Ok(Move {
            from: message,
            action: if is_labelled {
                let is_inbox = to == INBOX;
                let name = if is_inbox {
                    StepAction::INBOX_LABEL.into()
                } else {
                    to
                };
                StepAction::Label { name, on: true }
            } else {
                StepAction::Move { to }
            },
            outcome,
            labels,
        })
    }

    /// Takes the label of the inbox off, through a copy that stays. Without
    /// one here, the message goes to All Mail, which means the same. When the
    /// user hides All Mail from mail programs, only a folder of its own keeps
    /// archived mail in sight.
    fn archive_label(&mut self, message: Standing) -> Result<Move, MailError> {
        if takes_labels_off(message.role) {
            let to = self.archive_of(&message)?;
            return self.to_folder(message, to);
        }
        let copies = self.store.copies(&message.key)?;
        let Some(inbox) = copies.iter().find(|copy| copy.role == FolderRole::Inbox) else {
            // It is archived already.
            let stays = message.folder_name.clone();
            return self.to_folder(message, stays);
        };
        let stays = |copy: &&Standing| {
            copy.uid.is_some()
                && !takes_labels_off(copy.role)
                && !matches!(copy.role, FolderRole::Inbox | FolderRole::Drafts)
        };
        let anchor = copies
            .iter()
            .filter(stays)
            .min_by_key(|copy| !is_all_mail(&copy.folder_name, copy.role));
        let (Some(anchor), Some(uid)) = (anchor, inbox.uid) else {
            let to = self.archive_of(&message)?;
            return self.to_folder(inbox.clone(), to);
        };
        self.plan
            .inboxes
            .insert(message.key.clone(), (inbox.folder, uid));
        Ok(Move {
            from: Standing {
                seen: inbox.seen,
                flagged: inbox.flagged,
                ..anchor.clone()
            },
            action: StepAction::Label {
                name: StepAction::INBOX_LABEL.into(),
                on: false,
            },
            outcome: ItemOutcome::Waiting,
            labels: Vec::new(),
        })
    }

    /// All Mail, or a folder for the archive when it is hidden.
    fn archive_of(&mut self, message: &Standing) -> Result<String, MailError> {
        let folders = self.store.folders(Some(message.key.account()))?;
        let all_mail = folders
            .into_iter()
            .find(|folder| is_all_mail(&folder.remote_name, folder.role));
        match all_mail {
            Some(folder) => Ok(folder.remote_name),
            None => self.target(&message.key),
        }
    }

    /// The labels that a message has besides the folder it is taken from.
    fn labels_beside(&self, message: &Standing) -> Result<Vec<String>, MailError> {
        let copies = self.store.copies(&message.key)?;
        let labels = copies.into_iter().filter_map(|copy| match copy.role {
            _ if copy.folder == message.folder => None,
            FolderRole::Inbox => Some(StepAction::INBOX_LABEL.to_owned()),
            // The others are no labels that can be put on.
            FolderRole::Other | FolderRole::Archive
                if !is_all_mail(&copy.folder_name, copy.role) =>
            {
                Some(copy.folder_name)
            }
            _ => None,
        });
        Ok(labels.collect())
    }
}

/// Gmail names its own folders below one that nobody else can use. Those with
/// another meaning have another role, or are not read at all.
pub(super) fn is_all_mail(name: &str, role: FolderRole) -> bool {
    matches!(role, FolderRole::Other | FolderRole::Archive)
        && ["[Gmail]/", "[Google Mail]/"]
            .iter()
            .any(|folder| name.starts_with(folder))
}

pub(super) fn takes_labels_off(role: FolderRole) -> bool {
    matches!(role, FolderRole::Trash | FolderRole::Spam)
}

/// What the server lost can only change here, and has with that.
fn here_only(message: &Standing) -> ItemOutcome {
    if message.is_lost {
        ItemOutcome::Done
    } else {
        ItemOutcome::Waiting
    }
}

fn mark(message: Standing, flag: Flag, on: bool) -> Move {
    let now = match flag {
        Flag::Seen => message.seen,
        Flag::Flagged => message.flagged,
    };
    Move {
        outcome: if now == on {
            ItemOutcome::Unchanged
        } else {
            here_only(&message)
        },
        from: message,
        action: StepAction::Mark { flag, on },
        labels: Vec::new(),
    }
}

fn delete(message: Standing) -> Result<Move, MailError> {
    // Anywhere else, Gmail would only take a label off and keep the message.
    if message.key.gmail_id().is_some() && !takes_labels_off(message.role) {
        return Err(MailError::Refused(
            "Gmail deletes only from the trash and from spam".into(),
        ));
    }
    Ok(Move {
        outcome: here_only(&message),
        from: message,
        action: StepAction::Delete,
        labels: Vec::new(),
    })
}
