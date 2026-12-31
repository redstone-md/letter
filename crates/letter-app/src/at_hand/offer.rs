//! What a mail offers, and to whom it is refused.

use std::fmt;

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{
    ContentMark, Facts, OneTimeCode, Place, Relation, SenderFacts, Standing, confirming_link,
    one_time_code, registrable_or_self,
};
use letter_core::MessageContent;
use letter_mail::{MailError, MailStore, MessageId};

use crate::mail::registered_domain;

/// Links that confirm an address seldom live longer, and nobody waits longer
/// for one.
const LINK_LIFE: TimeDelta = TimeDelta::hours(24);

/// Letters of a domain. It is never cut, because its end says whose it is.
const LONGEST_IN_ROW: usize = 32;

/// What a mail offers as one button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AtHand {
    Code(FreshCode),
    Confirm(ConfirmingLink),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreshCode {
    pub code: OneTimeCode,
    pub until: DateTime<Utc>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ConfirmingLink {
    pub target: String,
    pub until: DateTime<Utc>,
}

/// Whoever has the link has the account.
impl fmt::Debug for ConfirmingLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConfirmingLink")
            .field("until", &self.until)
            .finish_non_exhaustive()
    }
}

impl ConfirmingLink {
    /// The registered part of the host alone. In "shop.example.evil.test" the
    /// beginning is what its owner likes to show.
    pub fn domain(&self) -> String {
        registered_domain(&self.target).unwrap_or_else(|| self.target.clone())
    }
}

impl FreshCode {
    /// The code of a text that came at this moment.
    pub fn of(subject: &str, body: &str, came_at: DateTime<Utc>) -> Option<Self> {
        let code = one_time_code(&format!("{subject}\n{body}"))?;
        let until = came_at + code.life();
        Some(Self { code, until })
    }

    pub fn is_fresh(&self, now: DateTime<Utc>) -> bool {
        now < self.until
    }
}

impl AtHand {
    pub fn until(&self) -> DateTime<Utc> {
        match self {
            Self::Code(code) => code.until,
            Self::Confirm(link) => link.until,
        }
    }

    pub fn is_fresh(&self, now: DateTime<Utc>) -> bool {
        now < self.until()
    }

    /// Reads it from a mail, unless its time must be over. Nothing in Spam is
    /// offered: a forger proves the domain that he bought, too. Not for the
    /// interface thread.
    pub fn read(
        store: &MailStore,
        id: MessageId,
        place: Place,
        facts: &Facts,
    ) -> Result<Option<Self>, MailError> {
        let came_at = came_at(id);
        let is_trusted = facts.sender.standing == Standing::Proven && place != Place::Spam;
        if !is_trusted || came_at + LINK_LIFE < Utc::now() {
            return Ok(None);
        }
        if facts.marks.contains(&ContentMark::Code) {
            let message = store.message(id)?;
            if let Some(code) = FreshCode::of(&message.subject, &message.body, came_at) {
                return Ok(Some(Self::Code(code)));
            }
        }
        Ok(Self::confirming(&store.content(id)?, facts, came_at))
    }

    /// The same for the row of a list. There a link of somebody new waits until
    /// the mail is open and shows who asks, and so does one whose domain is too
    /// long to stand there whole.
    pub fn for_row(self, sender: &SenderFacts) -> Option<Self> {
        let is_shown = match &self {
            Self::Code(_) => true,
            Self::Confirm(link) => {
                sender.relation != Relation::New && link.domain().chars().count() <= LONGEST_IN_ROW
            }
        };
        is_shown.then_some(self)
    }

    fn confirming(content: &MessageContent, facts: &Facts, came_at: DateTime<Utc>) -> Option<Self> {
        let link = confirming_link(content, &facts.sender)?;
        Some(Self::Confirm(ConfirmingLink {
            target: link.target.clone(),
            until: came_at + LINK_LIFE,
        }))
    }
}

/// Who is behind an address, whatever name stands beside it.
pub fn sender_domain(email: &str) -> String {
    let domain = email.rsplit_once('@').map_or(email, |(_, domain)| domain);
    registrable_or_self(domain)
}

/// When a mail came, as its place in every list says it.
pub fn came_at(id: MessageId) -> DateTime<Utc> {
    id.listed_at().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use letter_attention::{Party, Proof};

    use super::*;

    fn sender(relation: Relation) -> SenderFacts {
        SenderFacts {
            party: Party::Person("noreply@shop.example".into()),
            name: "Shop".into(),
            address: "noreply@shop.example".into(),
            standing: Standing::Proven,
            proof: Proof::None,
            relation,
            is_forwarded_by_me: false,
            answers_go_elsewhere: false,
        }
    }

    #[test]
    fn a_link_names_the_domain_that_was_registered() {
        let offer = |target: &str| {
            AtHand::Confirm(ConfirmingLink {
                target: target.to_owned(),
                until: Utc::now(),
            })
        };
        let long = "https://shop.example.account-verification.evil.test/";
        let AtHand::Confirm(link) = offer(long) else {
            unreachable!("a link");
        };
        assert_eq!(link.domain(), "evil.test");
        assert!(offer(long).words().ends_with("opens evil.test"));

        let known = sender(Relation::KnownOrganisation);
        assert!(offer(long).for_row(&known).is_some());
        assert!(offer(long).for_row(&sender(Relation::New)).is_none());
        let endless = format!("https://{}.test/", "shop-example-".repeat(3) + "login");
        assert!(offer(&endless).for_row(&known).is_none());
    }

    #[test]
    fn a_sender_is_named_by_the_registered_domain() {
        assert_eq!(sender_domain("a@mail.shop.example"), "shop.example");
    }
}
