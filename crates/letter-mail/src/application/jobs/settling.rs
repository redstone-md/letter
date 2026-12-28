//! What the answer of the server means for the store of this computer.

use std::collections::HashMap;

use letter_core::MessageKey;

use super::{
    effect::{Effect, Numbers},
    local::{Local, marks, spot},
    plan::takes_labels_off,
    work::Report,
};
use crate::{
    domain::{
        error::MailError,
        job::{ItemOutcome, NewStep, StepItem},
    },
    infrastructure::storage::Marks,
};

impl Local {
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
                // Left alone from the start, because another device had moved it
                // before: it stands where that one put it.
                let stayed = |at: usize, outcome| {
                    report.known_before[at] && outcome == ItemOutcome::ChangedElsewhere
                };
                let arrives = |at, outcome| has_arrived(outcome) && !stayed(at, outcome);
                let each = || {
                    let items = step.items.iter().zip(&report.result.items).enumerate();
                    items.filter(|(_, (item, _))| item.is_waiting())
                };
                let back = each().filter(|(at, (_, (outcome, _)))| !arrives(*at, *outcome));
                self.revert(step, back.map(|(_, (item, _))| item))?;
                let arrived = || {
                    each()
                        .filter(|(at, (_, (outcome, _)))| arrives(*at, *outcome))
                        .map(|(_, item)| item)
                };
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
            Effect::Remove(_) => self.miss_what_stayed(step, report),
            Effect::None => Ok(()),
        }
    }

    /// `release` for a step that has a result.
    pub fn let_go(&self, step: &NewStep, report: &Report) -> Result<(), MailError> {
        self.release(step)?;
        // A synchronisation that ran meanwhile took them for known.
        self.miss_what_stayed(step, report)
    }

    /// Mail that is gone here and that the server did not erase comes back
    /// with the next synchronisation.
    fn miss_what_stayed(&self, step: &NewStep, report: &Report) -> Result<(), MailError> {
        let mut items = step.items.iter().zip(&report.result.items);
        let has_stayed = items.any(|(item, (outcome, _))| {
            item.is_waiting() && !matches!(outcome, ItemOutcome::Done | ItemOutcome::Gone)
        });
        match Effect::of(&self.store, step)? {
            Effect::Remove(folder) if has_stayed => self.store.look_for_missing(folder),
            _ => Ok(()),
        }
    }
}

/// Whether the message is where the step wanted it, whoever brought it there.
fn has_arrived(outcome: ItemOutcome) -> bool {
    use ItemOutcome::{ChangedElsewhere, Done, Unchanged};
    matches!(outcome, Done | Unchanged | ChangedElsewhere)
}
