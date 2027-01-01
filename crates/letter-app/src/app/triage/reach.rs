//! How far a decision goes (section 3): one text, an address or a domain.

use letter_attention::{
    Facts, Ledger, MailKind, Party, PortError, Relation, Standing, Target, read_records,
    registrable_or_self,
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

    /// For a confirmed person the address, for anybody else mail like this.
    pub fn visible(&self) -> Option<Target> {
        if is_confirmed_person(&self.0) {
            self.address()
        } else {
            self.text()
        }
    }

    /// Somebody with earlier normal mail, an important organisation, or whoever
    /// passes on the mail of others never becomes spam as a whole.
    pub fn spam(&self, work: &WorkStore) -> Result<Option<Target>, PortError> {
        let sender = &self.0.sender;
        let is_important = match &sender.party {
            Party::Organisation(id) => work
                .organisation(id.as_str())?
                .is_some_and(|organisation| organisation.is_important),
            Party::Person(_) => false,
        };
        // A form on a web site sends the words of everybody from one address, and
        // the answers go to whoever wrote them.
        let passes_on = sender.answers_go_elsewhere && !self.0.is_bulk;
        if is_important || passes_on || sender.relation.is_known() {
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

    pub fn party(&self) -> &Party {
        &self.0.sender.party
    }

    pub fn is_bulk(&self) -> bool {
        self.0.is_bulk
    }

    pub fn has_spam_signs(&self) -> bool {
        !self.0.spam_signs.is_empty()
    }

    pub fn address(&self) -> Option<Target> {
        let address = &self.0.sender.address;
        (!address.is_empty()).then(|| Target::Sender(address.clone()))
    }
}

/// Whether a decision may reach everything from this address. A service that
/// passes on the words of people is no person.
fn is_confirmed_person(facts: &Facts) -> bool {
    let sender = &facts.sender;
    !facts.is_bulk
        && sender.standing == Standing::Proven
        && (matches!(sender.party, Party::Person(_))
            || matches!(sender.relation, Relation::KnownPerson { .. }))
}

/// Mail that a person wrote, also through a service. Good for bringing mail
/// back, too wide for letting everything from an address pass.
pub(super) fn is_from_person(facts: &Facts) -> bool {
    let sender = &facts.sender;
    !facts.is_bulk
        && (matches!(sender.party, Party::Person(_))
            || matches!(sender.relation, Relation::KnownPerson { .. })
            || facts.kind == MailKind::Person)
}

#[cfg(test)]
mod tests {
    use letter_attention::{OrganisationId, Proof, SenderFacts, TextFacts, TextKey, TextPrint};
    use letter_core::AlternativeKind;

    use super::*;

    const ADDRESS: &str = "help@desk.example";

    fn mail(party: Party, standing: Standing) -> Reach {
        Reach(Facts {
            kind: MailKind::Person,
            sender: SenderFacts {
                party: party.clone(),
                name: String::new(),
                address: ADDRESS.into(),
                standing,
                proof: Proof::ServerResults,
                relation: Relation::New,
                is_forwarded_by_me: false,
                answers_go_elsewhere: false,
            },
            text: TextFacts::default(),
            prints: vec![TextPrint {
                part: AlternativeKind::Plain,
                key: TextKey("text".into()),
                party,
                subject_mask: String::new(),
                sender_name: None,
                sentences: Vec::new(),
                repeated: Vec::new(),
                alone: Vec::new(),
                pictures: Vec::new(),
                link_domains: Vec::new(),
                file_types: Vec::new(),
                picture_sizes: Vec::new(),
                units: Vec::new(),
                asking: Vec::new(),
                addresses: Vec::new(),
                is_complete: true,
            }],
            is_addressed_to_me: true,
            recipients: 1,
            is_bulk: false,
            answers: None,
            appointment: None,
            failure: None,
            gaps: Vec::new(),
            spam_signs: Vec::new(),
            state: None,
            has_unclear_state: false,
            figures: Vec::new(),
            marks: Vec::new(),
        })
    }

    #[test]
    fn stay_visible_reaches_everything_only_from_a_confirmed_person() {
        let person = || Party::Person(ADDRESS.into());
        let desk = Party::Organisation(OrganisationId::new("desk.example"));
        let text = Some(Target::Text(vec![TextKey("text".into())]));

        assert_eq!(mail(desk, Standing::Proven).visible(), text);
        assert_eq!(mail(person(), Standing::NotConfirmed).visible(), text);
        let everything = Some(Target::Sender(ADDRESS.into()));
        assert_eq!(mail(person(), Standing::Proven).visible(), everything);
    }

    /// The next customer who writes through the form is not to blame.
    #[test]
    fn spam_through_a_form_says_nothing_about_its_address() {
        let work = WorkStore::in_memory().expect("a work store");
        let mut form = mail(Party::Person(ADDRESS.into()), Standing::Proven);
        let spam = |form: &Reach| form.spam(&work).expect("a target");
        assert_eq!(spam(&form), Some(Target::Sender(ADDRESS.into())));
        form.0.sender.answers_go_elsewhere = true;
        assert_eq!(spam(&form), form.text());
    }
}
