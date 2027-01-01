//! What the mail offers or threatens, and what has to stand beside it.

use letter_core::SectionKind;

use super::{phrases, structure};
use crate::{
    domain::{amount::names_fortune, mask::within},
    model::{
        evidence::Evidence,
        spam::{Offer, SpamSign},
    },
};

/// No offer hides behind so much text.
const LONGEST: usize = 20_000;

/// The gravest offer that the words name and the mail bears out. News about
/// blackmail has no wallet, a real shop lets its readers unsubscribe, and the
/// real mailbox leads to its own server.
pub(super) fn of(evidence: &Evidence, signs: &[SpamSign]) -> Option<Offer> {
    let has = |sign: SpamSign| signs.contains(&sign);
    let is_nobodys = has(SpamSign::RandomAddress) || has(SpamSign::ToNobody);
    let is_meant = |offer: &Offer| match offer {
        Offer::Blackmail => has(SpamSign::Wallet) || has(SpamSign::PosesAsYou) || is_nobodys,
        Offer::AccountTrap => {
            is_nobodys || (has(SpamSign::LinkElsewhere) && !structure::is_named_by_domain(evidence))
        }
        Offer::Invoice => {
            (has(SpamSign::RandomAddress) && has(SpamSign::ToNobody))
                || (is_nobodys && has(SpamSign::FileToOpen))
        }
        Offer::Sale => !evidence.content.is_bulk(),
        _ => true,
    };
    let text = new_text(evidence);
    let offers = phrases::offers(within(&text, LONGEST)).into_iter();
    // Whoever writes to nobody by name and wants the answer elsewhere has no such
    // sums to give away.
    let is_hidden = is_nobodys && has(SpamSign::AnswersElsewhere);
    let fortune = (is_hidden && names_fortune(&text)).then_some(Offer::AdvanceFee);
    let said = offers.filter(is_meant).max_by_key(|offer| offer.weight());
    said.filter(|it| it.weight() > 2).or(fortune).or(said)
}

/// Of what the sender wrote now.
fn new_text(evidence: &Evidence) -> String {
    let content = &evidence.content;
    let mut text = content.subject.clone();
    for part in &content.alternatives {
        for (_, piece) in part.pieces(SectionKind::Newest) {
            text.push('\n');
            text.push_str(piece);
        }
    }
    text
}
