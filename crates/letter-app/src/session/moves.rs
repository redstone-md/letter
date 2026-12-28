//! Moves that a server still works on.

use std::collections::HashMap;

use gpui::Context;
use letter_attention::ReturnItem;
use letter_core::MessageKey;
use letter_mail::{FolderRole, MailError, Message, MessageId};
use rust_i18n::t;

use super::{Offer, Session};

/// Messages on their way to another folder. The lists leave them out, unless
/// the user took the move back.
#[derive(Debug, Default)]
pub struct Moves(HashMap<MessageId, Move>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Move {
    UnderWay,
    /// Taken back before the server answered. It still carries out the move, so
    /// the message has to go back to this folder afterwards.
    Recalled(FolderRole),
}

impl Moves {
    /// A new move replaces what was wished for the message before.
    pub fn start(&mut self, id: MessageId) {
        self.0.insert(id, Move::UnderWay);
    }

    pub fn hides(&self, id: MessageId) -> bool {
        self.0.get(&id) == Some(&Move::UnderWay)
    }

    /// Notes that a message shall return to `origin`. False when its move is
    /// over, so that the way back can start now.
    pub fn recall(&mut self, id: MessageId, origin: FolderRole) -> bool {
        let Some(known) = self.0.get_mut(&id) else {
            return false;
        };
        *known = Move::Recalled(origin);
        true
    }

    /// Shows a message again whose way back somebody else sees to.
    pub fn show(&mut self, id: MessageId) {
        self.0.remove(&id);
    }

    /// The server answered. Returns the folder the message has to go back to.
    pub fn finish(&mut self, id: MessageId) -> Option<FolderRole> {
        match self.0.remove(&id)? {
            Move::UnderWay => None,
            Move::Recalled(origin) => Some(origin),
        }
    }
}

impl Session {
    /// Confirms a move, with the way back to the folder the mail came from.
    pub(super) fn offer_return(
        &mut self,
        message: &Message,
        role: FolderRole,
        cx: &mut Context<Self>,
    ) {
        let mut text = t!(format!("moved.{}", role.as_str())).into_owned();
        // A moved mail does not settle what it asks for.
        let case = self.attention.case_of(&message.key).map(|case| case.id);
        let item = ReturnItem::Mail(message.key.clone());
        if case.is_some() {
            text = format!("{text}. {}", t!("bar.case_stays"));
        } else if role == FolderRole::Archive && self.attention.unclear_entry(&item).is_some() {
            text = format!("{text}. {}", t!("bar.unclear_stays"));
        }
        let offer = case.map(Offer::CloseCase);
        let origin = self
            .mail
            .folders
            .iter()
            .find(|folder| folder.id == message.folder)
            .map(|folder| folder.role)
            // The server is asked by role, and own folders have none.
            .filter(|origin| *origin != FolderRole::Other && *origin != role);
        let Some(origin) = origin else {
            self.inform(text, cx);
            return self.offer(offer);
        };
        let (id, key) = (message.id, message.key.clone());
        self.inform_undoable(text, cx, move |session, cx| {
            if session.mail.moves.recall(id, origin) {
                session.reload(cx);
            } else {
                session.bring_back(id, &key, role, origin, cx);
            }
        });
        self.offer(offer);
    }

    /// Moves a message from `role`, where it was put, back to `origin`.
    pub(super) fn bring_back(
        &mut self,
        id: MessageId,
        key: &MessageKey,
        role: FolderRole,
        origin: FolderRole,
        cx: &mut Context<Self>,
    ) {
        let store = &self.services.store;
        // Synchronisation may have put the server's copy in place of this one.
        // Copies in other folders were never moved and stay where they are.
        let moved = store.message(id).ok().or_else(|| {
            let is_there = |copy: &Message| {
                self.mail
                    .folders
                    .iter()
                    .any(|folder| folder.id == copy.folder && folder.role == role)
            };
            let copies = store.ids_of(key).ok()?;
            let mut copies = copies.into_iter().filter_map(|id| store.message(id).ok());
            copies.find(is_there)
        });
        match moved {
            Some(message) => self.move_message(&message, origin, cx),
            None => {
                self.report(MailError::NotOnServer);
                self.reload(cx);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_move_taken_back_too_early_is_made_good_after_the_answer() {
        let (mut moves, id) = (Moves::default(), MessageId(1));
        moves.start(id);
        assert!(moves.hides(id));

        assert!(moves.recall(id, FolderRole::Inbox));
        assert!(!moves.hides(id), "the row returns at once");
        assert_eq!(moves.finish(id), Some(FolderRole::Inbox));

        assert!(!moves.recall(id, FolderRole::Inbox), "nothing is under way");
    }

    #[test]
    fn a_new_move_replaces_the_way_back() {
        let (mut moves, id) = (Moves::default(), MessageId(1));
        moves.start(id);
        moves.recall(id, FolderRole::Inbox);
        moves.start(id);
        assert!(moves.hides(id));
        assert_eq!(moves.finish(id), None);
    }
}
