//! The part of a step that happens in the store of this computer: at once, and
//! once more when the server has answered.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use letter_core::MessageKey;

use super::effect::{Effect, Numbers};
use crate::{
    domain::{
        error::MailError,
        folder::FolderId,
        job::{Flag, ItemOutcome, NewStep, StepItem},
    },
    infrastructure::storage::{Heard, Hold, MailStore, Marks, Spot, Travel},
};

pub(super) struct Local {
    pub store: Arc<MailStore>,
    /// Numbers that messages had in the inbox of Gmail before they were
    /// archived. A step names the folder that keeps them.
    inboxes: Mutex<HashMap<MessageKey, (FolderId, u32)>>,
}

impl Local {
    pub fn new(store: Arc<MailStore>) -> Self {
        Self {
            store,
            inboxes: Mutex::default(),
        }
    }

    pub fn remember(&self, inboxes: HashMap<MessageKey, (FolderId, u32)>) {
        self.inboxes().extend(inboxes);
    }

    /// Keeps synchronisation from taking a waiting step back.
    pub fn hold(&self, step: &NewStep) -> Result<(), MailError> {
        self.store.hold(&self.hold_of(step)?);
        Ok(())
    }

    /// Lets go of what `hold` took for the same step, and returns the flags
    /// that the server told meanwhile.
    pub fn release(&self, step: &NewStep) -> Result<Vec<Heard>, MailError> {
        let heard = self.store.release(&self.hold_of(step)?);
        let mut inboxes = self.inboxes();
        for item in &step.items {
            inboxes.remove(&item.key);
        }
        Ok(heard)
    }

    /// Lets go of a step that will not happen. What other devices changed
    /// meanwhile shows now, for some servers tell of it only once.
    pub fn give_way(&self, step: &NewStep) -> Result<(), MailError> {
        for Heard { key, folder, flags } in self.release(step)? {
            self.store
                .mark(folder, &[(key, Spot::Any, Marks::both(flags))])?;
        }
        match Effect::of(&self.store, step)? {
            Effect::Remove(folder) => self.store.look_for_missing(folder),
            _ => Ok(()),
        }
    }

    /// Has the folders of a step compared with the server, flags included.
    pub fn doubt(&self, step: &NewStep) -> Result<(), MailError> {
        let folders = match Effect::of(&self.store, step)? {
            Effect::Mark(folder, ..) | Effect::Remove(folder) => vec![folder],
            Effect::Travel { from, to, .. } => vec![from, to],
            Effect::None => Vec::new(),
        };
        for folder in folders {
            self.store.look_for_missing(folder)?;
            self.store.doubt_flags(folder)?;
        }
        Ok(())
    }

    fn hold_of(&self, step: &NewStep) -> Result<Hold, MailError> {
        let waiting = || step.items.iter().filter(|item| item.is_waiting());
        let numbered = |folder| waiting().filter_map(move |item| Some((folder, item.uid?)));
        Ok(match Effect::of(&self.store, step)? {
            Effect::Mark(folder, ..) => Hold {
                marked: waiting().map(|item| (item.key.clone(), folder)).collect(),
                ..Hold::default()
            },
            Effect::Travel {
                numbers: Numbers::Both,
                from,
                ..
            }
            | Effect::Remove(from) => Hold {
                leaving: numbered(from).collect(),
                ..Hold::default()
            },
            Effect::Travel {
                numbers: Numbers::To,
                ..
            } => {
                let inboxes = self.inboxes();
                Hold {
                    leaving: waiting()
                        .filter_map(|item| inboxes.get(&item.key).copied())
                        .collect(),
                    ..Hold::default()
                }
            }
            Effect::Travel { .. } | Effect::None => Hold::default(),
        })
    }

    /// Makes the change here. Making it twice changes nothing more.
    pub fn apply(&self, step: &NewStep) -> Result<(), MailError> {
        let items = changed_here(step);
        match Effect::of(&self.store, step)? {
            Effect::Mark(folder, flag, on) => {
                let changes: Vec<_> = items
                    .map(|item| (item.key.clone(), spot(item), marks(flag, on)))
                    .collect();
                self.store.mark(folder, &changes)
            }
            Effect::Travel {
                from, to, numbers, ..
            } => {
                let travels: Vec<_> = items
                    .map(|item| Travel {
                        key: item.key.clone(),
                        spot: match numbers {
                            Numbers::To => Spot::Any,
                            Numbers::Both | Numbers::From => spot(item),
                        },
                        uid: None,
                    })
                    .collect();
                self.store.relocate(from, to, &travels)
            }
            Effect::Remove(folder) => {
                let gone: Vec<_> = items.map(|item| (item.key.clone(), spot(item))).collect();
                self.store.remove(folder, &gone)
            }
            Effect::None => Ok(()),
        }
    }

    /// Takes the change of these messages back. Those that were deleted here
    /// come back with the next synchronisation, which looks for them at once.
    pub fn revert<'a>(
        &self,
        step: &NewStep,
        items: impl Iterator<Item = &'a StepItem>,
    ) -> Result<(), MailError> {
        match Effect::of(&self.store, step)? {
            Effect::Mark(folder, flag, _) => {
                let changes: Vec<_> = items
                    .map(|item| {
                        let before = marks(flag, item.was(flag));
                        (item.key.clone(), spot(item), before)
                    })
                    .collect();
                self.store.mark(folder, &changes)
            }
            Effect::Travel {
                from, to, numbers, ..
            } => {
                let travels: Vec<_> = {
                    let inboxes = self.inboxes();
                    let number = |item: &StepItem| match numbers {
                        Numbers::To => inboxes.get(&item.key).map(|(_, uid)| *uid),
                        Numbers::Both | Numbers::From => item.uid,
                    };
                    items
                        .map(|item| Travel {
                            key: item.key.clone(),
                            spot: Spot::Waiting,
                            uid: number(item),
                        })
                        .collect()
                };
                self.store.relocate(to, from, &travels)
            }
            Effect::Remove(folder) => self.store.look_for_missing(folder),
            Effect::None => Ok(()),
        }
    }

    fn inboxes(&self) -> MutexGuard<'_, HashMap<MessageKey, (FolderId, u32)>> {
        self.inboxes.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The messages that `apply` changes; the others were in the wanted state.
pub(super) fn changed_here(step: &NewStep) -> impl Iterator<Item = &StepItem> {
    let is_changed =
        |item: &&StepItem| matches!(item.outcome, ItemOutcome::Waiting | ItemOutcome::Done);
    step.items.iter().filter(is_changed)
}

pub(super) fn spot(item: &StepItem) -> Spot {
    item.uid.map_or(Spot::Any, Spot::Numbered)
}

pub(super) fn marks(flag: Flag, on: bool) -> Marks {
    match flag {
        Flag::Seen => Marks {
            seen: Some(on),
            ..Marks::default()
        },
        Flag::Flagged => Marks {
            flagged: Some(on),
            ..Marks::default()
        },
    }
}
