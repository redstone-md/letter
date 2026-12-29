//! Who wrote, and how much that counts.

use super::Context;
use crate::{
    domain::{place::newsletter, role},
    model::{
        decision::Act,
        evidence::FoundIn,
        facts::MailKind,
        finding::{Loss, What},
        parties::{ObjectKind, Party},
        sender::{Relation, Standing},
    },
};

impl Context<'_> {
    pub fn is_proven(&self) -> bool {
        self.facts.sender.standing == Standing::Proven
    }

    pub fn is_contradicted(&self) -> bool {
        self.facts.sender.standing == Standing::Contradicted
    }

    pub fn is_known(&self) -> bool {
        // Marking an organisation as important is a relation (5.6).
        self.facts.sender.relation.is_known() || self.is_important()
    }

    /// Proven and known: only such a sender opens a case by itself.
    pub fn is_sure(&self) -> bool {
        self.is_proven() && self.is_known()
    }

    pub fn is_known_person(&self) -> bool {
        matches!(self.facts.sender.relation, Relation::KnownPerson { .. })
    }

    /// The address of an organisation behind which somebody else may sit
    /// tomorrow. One mail to it makes no acquaintance.
    pub fn is_desk(&self) -> bool {
        matches!(self.facts.sender.party, Party::Organisation(_))
            && role::is_desk(&self.facts.sender.address)
    }

    pub fn is_important(&self) -> bool {
        self.organisation
            .as_ref()
            .is_some_and(|organisation| organisation.is_important)
            || self.decisions.marks_organisation
    }

    /// The user said what happens to everything from here, the mail went to
    /// many, and nothing in it is the user's own.
    pub fn is_set_aside(&self) -> bool {
        let is_decided =
            self.decisions.sender.as_ref().is_some_and(|decision| {
                matches!(decision.content.act, Act::StayVisible | Act::Spam)
            });
        is_decided && self.facts.is_bulk && !self.matters() && self.own_objects().is_empty()
    }

    /// An organisation whose new texts must not pass unseen. The newsletter of
    /// a provider is not meant.
    pub fn matters(&self) -> bool {
        if self.is_important() {
            return true;
        }
        if newsletter::is_one(self) && self.facts.text.language.is_some() {
            return false;
        }
        self.organisation
            .as_ref()
            .is_some_and(|organisation| organisation.sends_infrastructure)
            || (self.facts.kind == MailKind::Infrastructure
                && matches!(self.facts.sender.party, Party::Organisation(_))
                // Offers of cheap servers fill the spam folder of the provider.
                && (!self.is_in_spam_folder() || self.is_known()))
    }

    /// "Banned 192.0.2.7 from attic": a server of the user writes this every
    /// day, and he let exactly this text pass. Nothing that is his, no day and
    /// no graver loss may stand in it.
    pub fn lets_loss_pass(&self) -> bool {
        let is_let_pass = self
            .decisions
            .text
            .as_ref()
            .is_some_and(|decision| decision.content.act == Act::StayVisible);
        is_let_pass
            && !self.is_proven()
            && self.deadlines().next().is_none()
            && self.own_objects().is_empty()
            && !self
                .counted()
                .any(|finding| finding.what == What::ExistingService)
            && self.losses().all(|(loss, _)| loss == Loss::Suspended)
    }

    pub fn is_in_spam_folder(&self) -> bool {
        self.evidence.found_in == FoundIn::Spam
    }

    /// A proven letter about one of the user's servers that the provider put
    /// among the spam, where nobody would look for it. Offers for "your
    /// website" name the domain and nothing else.
    pub fn names_hidden_object(&self) -> bool {
        self.is_in_spam_folder()
            && self.is_proven()
            && !self.facts.is_bulk
            && self
                .own_objects()
                .iter()
                .any(|(object, _)| object.kind != ObjectKind::Domain)
    }
}
