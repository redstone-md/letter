//! What a search found, one row for each conversation.

use std::collections::{HashMap, HashSet};

use letter_core::Place;
use letter_mail::{FolderRole, MailFolder, MessageSummary};

/// Folds the messages of one conversation into the row of the one that matters
/// most: a mail that waits for a decision, then the newest from another person,
/// then an own one. Spam and what was thrown away stand for themselves, because
/// no conversation shows them.
pub fn by_conversation(found: Vec<MessageSummary>, folders: &[MailFolder]) -> Vec<MessageSummary> {
    let aside = folders
        .iter()
        .filter(|folder| matches!(folder.role, FolderRole::Spam | FolderRole::Trash));
    let aside: HashSet<_> = aside.map(|folder| folder.id).collect();
    let mut rows: Vec<MessageSummary> = Vec::with_capacity(found.len());
    let mut places = HashMap::new();
    for message in found {
        if aside.contains(&message.folder) || message.thread_key.is_empty() {
            rows.push(message);
            continue;
        }
        let thread = (message.account.clone(), message.thread_key.clone());
        let place = *places.entry(thread).or_insert(rows.len());
        match rows.get_mut(place) {
            Some(row) if weight(&message) > weight(row) => *row = message,
            Some(_) => {}
            None => rows.push(message),
        }
    }
    rows
}

fn weight(message: &MessageSummary) -> u8 {
    let waits = matches!(message.place, Place::NeedsMe | Place::Unclear);
    match (message.outgoing, waits) {
        (true, _) => 0,
        (false, false) => 1,
        (false, true) => 2,
    }
}
