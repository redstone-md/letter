//! Turns the steps of a job around.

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
            if let StepAction::Mark { .. } = action
                && let Some(now) = moved_since(store, &folder, item)?
            {
                let restored = StepItem {
                    uid: now.uid,
                    was_seen: now.seen,
                    was_flagged: now.flagged,
                    labels_before: Vec::new(),
                    uid_after: None,
                    outcome: ItemOutcome::Waiting,
                    key: now.key,
                };
                groups.put(now.folder_name, now.uid_validity, action, restored);
                continue;
            }
            let is_lost = match &step.content.action {
                _ if item.uid.is_some() => false,
                _ => store.copies(&item.key)?.iter().any(|copy| copy.is_lost),
            };
            let stays = !matches!(step.content.action, StepAction::Move { .. });
            let restored = StepItem {
                key: item.key.clone(),
                uid: if stays { item.uid } else { item.uid_after },
                was_seen: seen_after(step, item),
                was_flagged: flagged_after(step, item),
                labels_before: item.labels_before.clone(),
                uid_after: None,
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
fn moved_since(
    store: &MailStore,
    folder: &str,
    item: &StepItem,
) -> Result<Option<Standing>, MailError> {
    let mut copies = store.copies(&item.key)?;
    let has_moved = copies.len() == 1 && copies[0].folder_name != folder && !copies[0].is_lost;
    Ok(copies.pop().filter(|_| has_moved))
}

/// Of a step that is still on its way, everything counts as changed: the way
/// back starts after it, and finds what was not.
fn has_changed(step: &Step, item: &StepItem) -> bool {
    match step.state {
        StepState::Done | StepState::Failed => item.outcome == ItemOutcome::Done,
        StepState::Sent | StepState::Waiting => {
            matches!(item.outcome, ItemOutcome::Done | ItemOutcome::Waiting)
        }
        StepState::Cancelled => false,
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
