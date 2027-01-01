use std::{collections::HashMap, sync::Arc};

use chrono::{DateTime, Utc};
use letter_attention::{
    Case, CaseState, History, Ledger, MessageKey, Party, Place, ReturnItem, Returns, SenderHistory,
    read_records,
};
use letter_mail::{MailError, MailStore, Message, MessageId};
use letter_settings::NotificationSettings;
use letter_work::WorkStore;

use super::{CaseFile, Dossier, Earlier, Letter};
use crate::{
    app::{presence::reminders_of, services::Services, triage::Fault},
    at_hand::AtHand,
    restoring::lacks_some,
};

/// Reads dossiers from both stores. Never on the interface thread.
#[derive(Clone)]
pub struct DossierReader {
    pub(super) store: Arc<MailStore>,
    pub(super) work: Arc<WorkStore>,
    notifications: NotificationSettings,
}

impl DossierReader {
    pub fn new(services: &Services, notifications: NotificationSettings) -> Self {
        Self {
            store: services.store.clone(),
            work: services.work.clone(),
            notifications,
        }
    }

    pub fn read(&self, thread: &[Message], selected: Option<MessageId>) -> Result<Dossier, Fault> {
        let mut letters = HashMap::new();
        for message in thread {
            if let Some(letter) = self.letter(message.id, message.place, message.outgoing)? {
                letters.insert(message.id, letter);
            }
        }
        let case = self
            .case_among(thread, selected)?
            .map(|case| self.case_file(case, &letters))
            .transpose()?
            .map(Arc::new);
        let mut dossier = Dossier {
            letters,
            case,
            meeting: None,
        };
        if let Some((message, part)) = dossier.invitation(thread) {
            dossier.meeting = self.meeting_news(message.id, part)?;
        }
        Ok(dossier)
    }

    /// The case that the page speaks of. An open one must not be hidden by one
    /// that is settled; then the opened message counts, then the newest.
    fn case_among(
        &self,
        thread: &[Message],
        selected: Option<MessageId>,
    ) -> Result<Option<Case>, Fault> {
        let mut best = None;
        for (position, message) in thread.iter().enumerate() {
            let Some(case) = self.work.case_of(&message.key)? else {
                continue;
            };
            let urgency = match case.state {
                CaseState::NeedsMe => 2,
                CaseState::Later => 1,
                CaseState::Done => 0,
            };
            let rank = (urgency, selected == Some(message.id), position);
            if best.as_ref().is_none_or(|(known, _)| *known < rank) {
                best = Some((rank, case));
            }
        }
        Ok(best.map(|(_, case)| case))
    }

    /// `None` when the message went away meanwhile. The others are still known.
    fn letter(
        &self,
        id: MessageId,
        place: Place,
        is_outgoing: bool,
    ) -> Result<Option<Letter>, Fault> {
        let read = || {
            let facts = read_records(&self.store.facts(id)?).facts;
            let received = facts.as_ref().filter(|_| !is_outgoing);
            let at_hand = received.map(|facts| AtHand::read(&self.store, id, place, facts));
            let content = self.store.content(id)?;
            Ok(Letter {
                lacks_letters: !is_outgoing && lacks_some(&content),
                content,
                at_hand: at_hand.transpose()?.flatten(),
                facts,
                is_outgoing,
                is_lost: self.store.is_lost(id)?,
            })
        };
        match read() {
            Ok(letter) => Ok(Some(letter)),
            Err(MailError::MessageNotFound(_)) => Ok(None),
            Err(error) => Err(error.into()),
        }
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
            reminders: match case.state {
                CaseState::NeedsMe => reminders_of(&case, &self.notifications, &self.work)?,
                CaseState::Later | CaseState::Done => Vec::new(),
            },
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
                Some(letter) => Some(letter.clone()),
                None => match self.store.message(id) {
                    Ok(message) => self.letter(id, message.place, message.outgoing)?,
                    Err(MailError::MessageNotFound(_)) => None,
                    Err(error) => return Err(error.into()),
                },
            };
            letters.extend(letter.map(|letter| (id, letter)));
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

#[cfg(test)]
mod tests {
    use letter_attention::ClosedBy;
    use letter_settings::Settings;

    use super::*;

    #[test]
    fn a_settled_case_does_not_hide_an_open_one() {
        let services = Services::demo(&Settings::default()).expect("the demo");
        let (store, work) = (&services.store, &services.work);
        let now = Utc::now();
        let cases = work.cases(CaseState::NeedsMe, now).expect("cases");
        let message = |case: &Case| {
            let id = store.ids_of(&case.messages[0]).expect("copies")[0];
            store.message(id).expect("the message")
        };
        let (open, settled) = (&cases[0], &cases[1]);
        let thread = [message(open), message(settled)];
        let reader = DossierReader::new(&services, NotificationSettings::default());
        let shown = |selected: &Message| {
            let dossier = reader.read(&thread, Some(selected.id)).expect("a dossier");
            dossier.case.expect("a case").case.id
        };
        assert_eq!(shown(&thread[0]), open.id);
        assert_eq!(shown(&thread[1]), settled.id);

        let done = work.set_state(settled.id, CaseState::Done, ClosedBy::You, now);
        done.expect("it is settled");

        assert_eq!(shown(&thread[1]), open.id);
    }
}
