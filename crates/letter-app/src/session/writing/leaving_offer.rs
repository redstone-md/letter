//! What can be sent to leave a newsletter, read from one of its mails.

use letter_attention::{Standing, Target, read_records};
use letter_mail::{MailStore, MessageId, Newsletter, Unsubscribe, UnsubscribeOffers};

use crate::app::dispatch::Dispatch;

/// What the sheet asks about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeavingOffer {
    pub message: MessageId,
    pub who: String,
    pub ways: UnsubscribeOffers,
    /// What becomes quiet with it.
    pub(super) target: Target,
    /// The user wanted to leave it before.
    pub former: Option<Unsubscribe>,
}

pub(super) enum Found {
    Offer(Box<LeavingOffer>),
    NotProven,
    NoWay,
}

impl Found {
    pub(super) fn read(
        store: &MailStore,
        dispatch: &Dispatch,
        id: MessageId,
    ) -> anyhow::Result<Self> {
        let (mail, content) = (store.message(id)?, store.content(id)?);
        let ways = UnsubscribeOffers::of(&content.bulk);
        let newsletter = Newsletter::of(&mail.account, &content);
        let Some(newsletter) = newsletter.filter(|_| !mail.outgoing && !ways.is_empty()) else {
            return Ok(Self::NoWay);
        };
        let facts = read_records(&store.facts(id)?).facts;
        if facts.is_none_or(|facts| facts.sender.standing != Standing::Proven) {
            return Ok(Self::NotProven);
        }
        let sender = mail.from.email.to_lowercase();
        Ok(Self::Offer(Box::new(LeavingOffer {
            message: id,
            who: mail.from.display_name().to_owned(),
            ways,
            target: match content.bulk.list_id {
                Some(list) => Target::Newsletter(list),
                None => Target::Sender(sender),
            },
            former: dispatch.unsubscriber.wish_about(&newsletter)?,
        })))
    }
}
