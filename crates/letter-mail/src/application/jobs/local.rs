//! The part of a step that happens in the store of this computer: at once, and
//! once more when the server has answered.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use letter_core::MessageKey;

use super::{
    effect::{Effect, Numbers},
    plan::takes_labels_off,
    work::Report,
};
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
    /// come back with the next synchronisation.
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
            Effect::Remove(_) | Effect::None => Ok(()),
        }
    }

    /// Brings the store in line with what the server said.
    pub fn settle(&self, step: &NewStep, report: &Report) -> Result<(), MailError> {
        let items = || {
            step.items
                .iter()
                .zip(&report.result.items)
                .filter(|(item, _)| item.is_waiting())
        };
        match Effect::of(&self.store, step)? {
            Effect::Mark(folder, flag, _) => {
                let mut own = HashMap::<&MessageKey, u32>::new();
                for (item, _) in items() {
                    *own.entry(&item.key).or_default() += 1;
                }
                let is_newer_here = |item: &StepItem, flags: &Option<(bool, bool)>| {
                    let own = own.get(&item.key).copied().unwrap_or_default();
                    let is_newer = self.store.is_marked_again(&item.key, folder, own);
                    if let Some(flags) = flags.filter(|_| is_newer) {
                        self.store.hear(&item.key, folder, flags);
                    }
                    is_newer
                };
                let seen_there = step.items.iter().zip(&report.flags);
                let changes: Vec<_> = seen_there
                    .zip(&report.result.items)
                    .filter(|((item, flags), _)| {
                        // A newer step has the last word.
                        item.is_waiting() && !is_newer_here(item, flags)
                    })
                    .filter_map(|((item, flags), (outcome, _))| {
                        let marks = match (flags, outcome) {
                            (Some(flags), _) => Marks::both(*flags),
                            // The next synchronisation notices that it is gone.
                            (None, ItemOutcome::Gone) => return None,
                            (None, _) => marks(flag, item.was(flag)),
                        };
                        Some((item.key.clone(), spot(item), marks))
                    })
                    .collect();
                self.store.mark(folder, &changes)
            }
            Effect::Travel {
                to,
                to_role,
                numbers,
                ..
            } => {
                let back = items().filter(|(_, (outcome, _))| !has_arrived(*outcome));
                self.revert(step, back.map(|(item, _)| item))?;
                let arrived = || items().filter(|(_, (outcome, _))| has_arrived(*outcome));
                if let Some(uid_validity) = report.result.uid_validity_after
                    && numbers != Numbers::From
                {
                    let known: Vec<_> = arrived()
                        .filter_map(|(item, (_, uid))| Some((item.key.clone(), (*uid)?)))
                        .collect();
                    self.store.number(to, uid_validity, &known)?;
                }
                if takes_labels_off(to_role) {
                    let keys: Vec<_> = arrived()
                        .filter(|(item, _)| item.key.gmail_id().is_some())
                        .map(|(item, _)| item.key.clone())
                        .collect();
                    self.store.keep_only_in(to, &keys)?;
                }
                Ok(())
            }
            Effect::Remove(_) | Effect::None => Ok(()),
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

/// Whether the message is where the step wanted it, whoever brought it there.
fn has_arrived(outcome: ItemOutcome) -> bool {
    use ItemOutcome::{ChangedElsewhere, Done, Unchanged};
    matches!(outcome, Done | Unchanged | ChangedElsewhere)
}

fn spot(item: &StepItem) -> Spot {
    item.uid.map_or(Spot::Any, Spot::Numbered)
}

fn marks(flag: Flag, on: bool) -> Marks {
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
