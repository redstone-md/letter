//! How far a decision goes (section 3): one text, an address or a domain.

use letter_attention::{
    Facts, Ledger, MailKind, Party, PortError, Relation, Target, read_records, registrable_or_self,
};
use letter_mail::{MailStore, MessageId};
use letter_work::WorkStore;

use super::Fault;

/// What the facts of a mail allow to decide about.
pub(super) struct Reach(Facts);

impl Reach {
    /// `None` while the mail waits for its analysis; then only the mail itself
    /// can be decided about.
    pub fn of(store: &MailStore, id: MessageId) -> Result<Option<Self>, Fault> {
        Ok(read_records(&store.facts(id)?).facts.map(Self))
    }

    /// Mail like this.
    pub fn text(&self) -> Option<Target> {
        let keys: Vec<_> = self
            .0
            .prints
            .iter()
            .map(|print| print.key.clone())
            .collect();
        (!keys.is_empty()).then_some(Target::Text(keys))
    }

    /// For a person the address, for anybody else mail like this.
    pub fn visible(&self) -> Option<Target> {
        if is_from_person(&self.0) {
            self.address()
        } else {
            self.text()
        }
    }

    /// Somebody with earlier normal mail, or an important organisation, never
    /// becomes spam as a whole.
    pub fn spam(&self, work: &WorkStore) -> Result<Option<Target>, PortError> {
        let sender = &self.0.sender;
        let is_important = match &sender.party {
            Party::Organisation(id) => work
                .organisation(id.as_str())?
                .is_some_and(|organisation| organisation.is_important),
            Party::Person(_) => false,
        };
        if is_important || sender.relation.is_known() {
            return Ok(self.text());
        }
        if self.0.is_bulk
            && matches!(sender.party, Party::Organisation(_))
            && let Some((_, domain)) = sender.address.rsplit_once('@')
        {
            return Ok(Some(Target::Domain(registrable_or_self(domain))));
        }
        Ok(self.address())
    }

    /// Everything a decision against this mail may have been about.
    pub fn every(&self) -> Vec<Target> {
        let sender = &self.0.sender;
        let domain = sender.address.rsplit_once('@');
        let domain = domain.map(|(_, domain)| Target::Domain(registrable_or_self(domain)));
        [self.text(), self.address(), domain]
            .into_iter()
            .flatten()
            .collect()
    }

    fn address(&self) -> Option<Target> {
        let address = &self.0.sender.address;
        (!address.is_empty()).then(|| Target::Sender(address.clone()))
    }
}

pub(super) fn is_from_person(facts: &Facts) -> bool {
    let sender = &facts.sender;
    !facts.is_bulk
        && (matches!(sender.party, Party::Person(_))
            || matches!(sender.relation, Relation::KnownPerson { .. })
            || facts.kind == MailKind::Person)
}
