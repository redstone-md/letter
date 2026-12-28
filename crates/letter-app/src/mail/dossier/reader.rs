use std::{collections::HashMap, sync::Arc};

use chrono::{DateTime, Utc};
use letter_attention::{
    Case, CaseState, History, Ledger, MessageKey, Party, ReturnItem, Returns, SenderHistory,
    read_records,
};
use letter_mail::{MailStore, Message, MessageId};
use letter_work::WorkStore;

use super::{CaseFile, Dossier, Earlier, Letter};
use crate::app::triage::Fault;

/// Reads dossiers from both stores. Never on the interface thread.
#[derive(Clone)]
pub struct DossierReader {
    pub(super) store: Arc<MailStore>,
    pub(super) work: Arc<WorkStore>,
}

impl DossierReader {
    pub fn new(store: Arc<MailStore>, work: Arc<WorkStore>) -> Self {
        Self { store, work }
    }

    pub fn read(&self, thread: &[Message]) -> Result<Dossier, Fault> {
        let mut letters = HashMap::new();
        for message in thread {
            letters.insert(message.id, self.letter(message.id, message.outgoing)?);
        }
        // The newest message that belongs to a case speaks for the thread.
        let mut case = None;
        for message in thread.iter().rev() {
            case = self.work.case_of(&message.key)?;
            if case.is_some() {
                break;
            }
        }
        let case = case
            .map(|case| self.case_file(case, &letters))
            .transpose()?;
        let mut dossier = Dossier {
            letters,
            case,
            moved_from: None,
        };
        if let Some((message, part)) = dossier.invitation(thread) {
            let letter = &dossier.letters[&message.id];
            dossier.moved_from = self.moved_from(message.id, part, letter)?;
        }
        Ok(dossier)
    }

    fn letter(&self, id: MessageId, is_outgoing: bool) -> Result<Letter, Fault> {
        Ok(Letter {
            content: self.store.content(id)?,
            facts: read_records(&self.store.facts(id)?).facts,
            is_outgoing,
            is_lost: self.store.is_lost(id)?,
        })
    }

    fn case_file(
        &self,
        case: Case,
        opened: &HashMap<MessageId, Letter>,
    ) -> Result<CaseFile, Fault> {
        let party = &case.content.party;
        let organisation = match party {
            Party::Organisation(id) => self.work.organisation(id.as_str())?,
            Party::Person(_) => None,
        };
        let history = self.work.party(party, Utc::now())?;
        Ok(CaseFile {
            wait: self.work.of(&ReturnItem::Case(case.id))?,
            letters: self.letters_of(&case, opened)?,
            earlier: self.earlier(&case)?,
            organisation,
            history,
            case,
        })
    }

    fn letters_of(
        &self,
        case: &Case,
        opened: &HashMap<MessageId, Letter>,
    ) -> Result<Vec<(MessageId, Letter)>, Fault> {
        let mut letters = Vec::new();
        for key in case.messages.iter().rev().take(MOST_LETTERS) {
            let copies = self.store.ids_of(key)?;
            let open = copies.iter().find(|id| opened.contains_key(id));
            let Some(id) = open.or(copies.first()).copied() else {
                continue;
            };
            let letter = match opened.get(&id) {
                Some(letter) => letter.clone(),
                None => self.letter(id, self.store.message(id)?.outgoing)?,
            };
            letters.push((id, letter));
        }
        Ok(letters)
    }

    /// Closed cases about the same thing, or of the same sender when the case
    /// names nothing of the user.
    fn earlier(&self, case: &Case) -> Result<Option<Earlier>, Fault> {
        let object = case.content.objects.first();
        let mut closed = self.work.cases(CaseState::Done, DateTime::UNIX_EPOCH)?;
        closed.retain(|other| {
            other.id != case.id
                && other.content.party == case.content.party
                && object.is_none_or(|object| other.content.objects.contains(object))
        });
        let times = closed.iter().filter_map(|other| {
            let (at, _) = other.closed?;
            Some((at, at - other.opened_at))
        });
        Ok(times.max().map(|(_, last_took)| Earlier {
            count: closed.len(),
            last_took,
            object: object.map(|object| object.value.clone()),
        }))
    }

    /// What earlier mail of a party showed.
    pub(super) fn history(&self, party: &Party) -> Result<SenderHistory, Fault> {
        Ok(self.work.party(party, Utc::now())?)
    }

    pub(super) fn first_copy(&self, key: &MessageKey) -> Result<Option<MessageId>, Fault> {
        Ok(self.store.ids_of(key)?.first().copied())
    }
}

/// A case with more mail than this still has its newest words at hand.
const MOST_LETTERS: usize = 30;
