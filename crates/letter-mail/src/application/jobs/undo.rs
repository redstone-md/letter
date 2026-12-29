//! Turns the steps of a job around.

use std::collections::HashMap;

use letter_core::MessageKey;

use super::{groups::Groups, plan::is_all_mail};
use crate::{
    domain::{
        error::MailError,
        folder::FolderRole,
        job::{ItemOutcome, NewStep, Step, StepAction, StepItem, StepState},
    },
    infrastructure::{
        imap::INBOX,
        storage::{MailStore, Standing},
    },
};

/// The steps that restore exactly what these steps changed, message by message.
pub(super) fn turned(store: &MailStore, steps: &[Step]) -> Result<Vec<NewStep>, MailError> {
    let mut groups = Groups::default();
    for step in steps {
        for item in &step.content.items {
            if !has_changed(step, item) {
                continue;
            }
            let Some((folder, uid_validity, action)) = way_back(store, step, item)? else {
                continue;
            };
            let stays = !matches!(step.content.action, StepAction::Move { .. });
            let uid = if stays { item.uid } else { item.uid_after };
            let copies = store.copies(&item.key)?;
            if let StepAction::Mark { .. } = action
                && let Some(now) = moved_since(&copies, &folder)
            {
                let restored = StepItem {
                    uid: now.uid,
                    was_seen: now.seen,
                    was_flagged: now.flagged,
                    labels_before: Vec::new(),
                    uid_after: None,
                    outcome: ItemOutcome::Waiting,
                    build: item.build,
                    key: now.key.clone(),
                };
                groups.put(now.folder_name.clone(), now.uid_validity, action, restored);
                continue;
            }
            let (uid, uid_validity) = match numbered_since(&copies, &folder, uid) {
                Some(now) => (now.uid, now.uid_validity),
                None => (uid, uid_validity),
            };
            let is_lost = match &step.content.action {
                _ if item.uid.is_some() => false,
                _ => copies.iter().any(|copy| copy.is_lost),
            };
            let restored = StepItem {
                key: item.key.clone(),
                uid,
                was_seen: seen_after(step, item),
                was_flagged: flagged_after(step, item),
                labels_before: item.labels_before.clone(),
                uid_after: None,
                build: item.build,
                outcome: if is_lost {
                    ItemOutcome::Done
                } else {
                    ItemOutcome::Waiting
                },
            };
            groups.put(folder, uid_validity, action, restored);
        }
    }
    Ok(groups.steps)
}

/// The only copy of a message that has left the folder where it was marked.
fn moved_since<'a>(copies: &'a [Standing], folder: &str) -> Option<&'a Standing> {
    match copies {
        [only] if only.folder_name != folder && !only.is_lost => Some(only),
        _ => None,
    }
}

/// The only copy in this folder, when it no longer goes by this number: the
/// message left the folder and came back since, or has not arrived yet.
fn numbered_since<'a>(
    copies: &'a [Standing],
    folder: &str,
    uid: Option<u32>,
) -> Option<&'a Standing> {
    let mut there = copies.iter().filter(|copy| copy.folder_name == folder);
    let (only, other) = (there.next()?, there.next());
    let is_other = uid.is_some() && only.uid != uid;
    (other.is_none() && is_other && !only.is_lost).then_some(only)
}

/// A step of an undo that was written down before the undone job had ended,
/// with what the server made of that one: the numbers of the messages where
/// they are now, and which were left alone, so that they are now as well.
pub(super) fn informed(step: &Step, origin: &[Step]) -> Step {
    let mut ended = HashMap::<&MessageKey, Vec<(&Step, &StepItem)>>::new();
    for step in origin {
        for item in &step.content.items {
            ended.entry(&item.key).or_default().push((step, item));
        }
    }
    let mut informed = step.clone();
    let content = &mut informed.content;
    let mut has_numbers = content.items.iter().any(|item| item.uid.is_some());
    for item in content.items.iter_mut().filter(|item| item.is_waiting()) {
        // Copies of one message cannot be told apart here.
        let Some([(origin, before)]) = ended.get(&item.key).map(Vec::as_slice) else {
            continue;
        };
        item.build = item.build.or(before.build);
        match (&origin.content.action, before.outcome) {
            (StepAction::Mark { .. } | StepAction::Move { .. }, ItemOutcome::ChangedElsewhere) => {
                item.outcome = ItemOutcome::ChangedElsewhere;
            }
            // It never left, so there is nothing to bring back.
            (StepAction::Move { .. }, ItemOutcome::Refused) => {
                item.outcome = ItemOutcome::Unchanged;
            }
            (StepAction::Move { to }, ItemOutcome::Done)
                if item.uid.is_none() && *to == content.folder =>
            {
                let Some(validity) = origin.uid_validity_after else {
                    continue;
                };
                if !has_numbers {
                    content.uid_validity = validity;
                    has_numbers = true;
                }
                if content.uid_validity == validity {
                    item.uid = before.uid_after;
                }
            }
            _ => {}
        }
    }
    informed
}

/// Of a step that is still on its way, everything counts as changed: the way
/// back starts after it, and finds what was not.
fn has_changed(step: &Step, item: &StepItem) -> bool {
    match step.state {
        StepState::Done | StepState::Failed => item.outcome == ItemOutcome::Done,
        StepState::Sent | StepState::Waiting => {
            matches!(item.outcome, ItemOutcome::Done | ItemOutcome::Waiting)
        }
        StepState::Prepared | StepState::Cancelled => false,
    }
}

fn way_back(
    store: &MailStore,
    step: &Step,
    item: &StepItem,
) -> Result<Option<(String, u32, StepAction)>, MailError> {
    let content = &step.content;
    let here = |action| Some((content.folder.clone(), content.uid_validity, action));
    Ok(match &content.action {
        StepAction::Mark { flag, on } => here(StepAction::Mark {
            flag: *flag,
            on: !on,
        }),
        StepAction::Label { name, on } => here(StepAction::Label {
            name: name.clone(),
            on: !on,
        }),
        StepAction::Move { to } => {
            let role = store.folder_named(&content.account, to)?;
            let was_archived = content.folder == INBOX
                && item.key.gmail_id().is_some()
                && is_all_mail(to, role.map_or(FolderRole::Other, |(_, role)| role));
            let back = if was_archived {
                StepAction::Label {
                    name: StepAction::INBOX_LABEL.into(),
                    on: true,
                }
            } else {
                StepAction::Move {
                    to: content.folder.clone(),
                }
            };
            Some((to.clone(), step.uid_validity_after.unwrap_or(0), back))
        }
        StepAction::Delete => None,
    })
}

fn seen_after(step: &Step, item: &StepItem) -> bool {
    use crate::domain::job::Flag::Seen;
    match step.content.action {
        StepAction::Mark { flag: Seen, on } => on,
        _ => item.was_seen,
    }
}

fn flagged_after(step: &Step, item: &StepItem) -> bool {
    use crate::domain::job::Flag::Flagged;
    match step.content.action {
        StepAction::Mark { flag: Flagged, on } => on,
        _ => item.was_flagged,
    }
}
