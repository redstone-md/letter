//! Signs of spam that nobody had to teach. Each is weak alone; only some of them
//! together say spam.

use crate::model::{
    evidence::Evidence,
    facts::{Facts, SenderFacts},
    finding::What,
    parties::ObjectKind,
    spam::{SpamSign, are_enough},
};

mod address;
mod letters;
mod names;
mod offer;
mod phrases;
mod structure;

/// All signs of a received mail, those of the address first.
pub(crate) fn signs(evidence: &Evidence, sender: &SenderFacts) -> Vec<SpamSign> {
    if evidence.is_outgoing {
        return Vec::new();
    }
    let mut signs = address::signs(evidence, sender);
    signs.extend(structure::signs(
        evidence,
        address::is_drawn_by_lot(evidence),
    ));
    let has = |sign: SpamSign| signs.contains(&sign);
    if has(SpamSign::ToSomebodyElse) && has(SpamSign::OnlyPictures) {
        let is_random = has(SpamSign::RandomAddress);
        if !is_random && address::is_odd(evidence) {
            signs.push(SpamSign::RandomAddress);
        }
        if !evidence.content.is_bulk() && !names::is_named(&evidence.content.sender()) {
            signs.push(SpamSign::UnrelatedName);
        }
    }
    let offer = offer::of(evidence, &signs);
    if offer.is_some_and(|it| it.is_business()) && address::is_private(evidence) {
        signs.push(SpamSign::PrivateMailbox);
    }
    signs.extend(offer.map(SpamSign::Offer));
    if evidence.spam.is_spam {
        signs.push(SpamSign::LikeSpam);
    }
    if evidence.spam.is_like_marked {
        signs.push(SpamSign::LikeMarked);
    }
    signs
}

/// Whether the signs settle where a mail stands, as far as the mail tells. A
/// sender the user knows, an answer to him, a report about his own mail and one
/// that names a server or address of his are never spam by signs.
pub(crate) fn is_plain_spam(facts: &Facts) -> bool {
    let mut findings = facts.text.findings.iter().filter(|found| found.counts);
    let names_mine = findings.any(
        |found| matches!(&found.what, What::Names(object) if object.kind != ObjectKind::Domain),
    );
    are_enough(&facts.spam_signs)
        && !names_mine
        && facts.failure.is_none()
        && facts.answers.is_none()
        && !facts.sender.relation.is_known()
}
