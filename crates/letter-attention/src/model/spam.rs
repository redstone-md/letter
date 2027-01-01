//! Signs of spam that need no training.

use serde::{Deserialize, Serialize};

/// One thing about a mail that honest mail rarely has. Each is a fact that the
/// interface can name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpamSign {
    /// To and Cc name only people the user has nothing to do with.
    ToSomebodyElse,
    /// To says "Recipients" and nobody.
    ToNobody,
    /// The part before the @ is a row of letters that no language has.
    RandomAddress,
    /// The name of the sender has nothing to do with the address. Looked at only
    /// in pictures for somebody else, from a sender without a way to unsubscribe:
    /// honest people have such addresses, too.
    UnrelatedName,
    /// Answers go to another organisation, and not to the same person there.
    AnswersElsewhere,
    /// It says to come from the user or from his server.
    PosesAsYou,
    /// Business is offered from an address at a public mail provider.
    PrivateMailbox,
    /// Pictures with links and next to no text.
    OnlyPictures,
    /// All links lead to domains that are not the sender's.
    LinkElsewhere,
    /// Any link, in a mail from a random address that can be no abbreviation.
    LinkToOpen,
    /// The sender lost letters: "nab?dka".
    LostLetters,
    /// The address of a wallet stands in it.
    Wallet,
    /// A web page, a program or an archive is attached.
    FileToOpen,
    Offer(Offer),
    /// The words of earlier spam stand in it.
    LikeSpam,
    /// The user called a mail with this name or subject spam.
    LikeMarked,
}

/// What the mail promises or threatens. One list of `words/spam/<code>.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Offer {
    AdvanceFee,
    Prize,
    Inheritance,
    Loan,
    EasyGain,
    Blackmail,
    AccountTrap,
    ParcelFee,
    Invoice,
    Ranking,
    Medicine,
    Dating,
    Gambling,
    /// An advertisement without a way to unsubscribe.
    Sale,
}

impl SpamSign {
    /// The gravest sign is named first.
    pub(crate) const fn weight(self) -> u32 {
        match self {
            Self::RandomAddress | Self::LikeMarked => 3,
            Self::ToSomebodyElse | Self::ToNobody | Self::PosesAsYou => 2,
            Self::Offer(offer) => offer.weight(),
            _ => 1,
        }
    }
}

impl Offer {
    pub const ALL: [Self; 14] = [
        Self::AdvanceFee,
        Self::Prize,
        Self::Inheritance,
        Self::Loan,
        Self::EasyGain,
        Self::Blackmail,
        Self::AccountTrap,
        Self::ParcelFee,
        Self::Invoice,
        Self::Ranking,
        Self::Medicine,
        Self::Dating,
        Self::Gambling,
        Self::Sale,
    ];

    /// Honest mail speaks of parcels, bills and prices all the time, of a dead
    /// client with millions hardly ever.
    pub(crate) const fn weight(self) -> u32 {
        match self {
            Self::ParcelFee | Self::Invoice | Self::Sale => 1,
            Self::Loan | Self::EasyGain | Self::Ranking => 2,
            _ => 3,
        }
    }

    pub(crate) const fn is_grave(self) -> bool {
        self.weight() >= 2
    }

    /// What a firm does under its own domain, if at all.
    pub(crate) const fn is_business(self) -> bool {
        matches!(
            self,
            Self::AdvanceFee
                | Self::Prize
                | Self::Inheritance
                | Self::Loan
                | Self::EasyGain
                | Self::Ranking
        )
    }
}

/// Whether the signs together say spam.
///
/// Honest mail has every single one, and many pairs: a clinic links to its
/// booking service, an aunt writes of an inheritance from a free mailbox, a club
/// writes to a hidden list. So only these combinations count, and links to
/// other sites, lost letters and a free mailbox decide nothing.
pub(crate) fn are_enough(signs: &[SpamSign]) -> bool {
    use SpamSign::*;
    let has = |sign: SpamSign| signs.contains(&sign);
    let offer = signs.iter().find_map(|sign| match sign {
        Offer(offer) => Some(*offer),
        _ => None,
    });
    let offers = |wanted: self::Offer| offer == Some(wanted);

    let comes_from_nowhere = has(RandomAddress)
        && (offer.is_some()
            || has(OnlyPictures)
            || has(LinkToOpen)
            || has(Wallet)
            || has(LikeSpam)
            || has(LikeMarked));
    let is_bait_for_anybody = offer.is_some_and(self::Offer::is_grave)
        && (has(ToSomebodyElse) || has(ToNobody))
        && (has(OnlyPictures)
            || has(Wallet)
            || has(AnswersElsewhere)
            || (has(ToNobody) && has(PrivateMailbox)));
    let is_bill_for_anybody = has(ToNobody) && has(FileToOpen) && offers(self::Offer::Invoice);
    let is_shop_for_anybody = has(ToSomebodyElse) && has(OnlyPictures) && has(UnrelatedName);
    let is_threat_in_your_name = has(PosesAsYou)
        && ((has(Wallet) && offers(self::Offer::Blackmail))
            || (has(LinkElsewhere) && offers(self::Offer::AccountTrap)));
    let gives_money_away = has(AnswersElsewhere)
        && (offers(self::Offer::AdvanceFee) || offers(self::Offer::Inheritance));
    let is_marked_campaign = has(LikeMarked) && has(OnlyPictures);

    comes_from_nowhere
        || is_bait_for_anybody
        || is_bill_for_anybody
        || is_shop_for_anybody
        || is_threat_in_your_name
        || gives_money_away
        || is_marked_campaign
}

/// Whether anything beside its words speaks for spam. The words of earlier spam
/// stand in honest mail of the same trade.
pub(crate) fn bear_out_words(signs: &[SpamSign]) -> bool {
    use SpamSign::{OnlyPictures, RandomAddress, ToNobody};
    let telling = [RandomAddress, ToNobody, OnlyPictures];
    signs.iter().any(|sign| telling.contains(sign))
}

#[cfg(test)]
mod tests {
    use super::{Offer::*, SpamSign::*, *};

    #[test]
    fn what_honest_mail_has_too_is_never_enough() {
        for signs in [
            // A clinic with a booking service, a mailbox provider.
            vec![LinkElsewhere, Offer(Medicine)],
            vec![LinkElsewhere, Offer(AccountTrap)],
            // A relative, a charity, a raffle.
            vec![PrivateMailbox, Offer(Inheritance)],
            vec![PrivateMailbox, LinkElsewhere, Offer(AdvanceFee)],
            // Somebody who asks for help.
            vec![Wallet, Offer(Blackmail)],
            // An office with initials for an address.
            vec![RandomAddress, LinkElsewhere],
            // An invitation through a hidden copy.
            vec![ToSomebodyElse, AnswersElsewhere, LinkElsewhere, FileToOpen],
            // An old program.
            vec![ToNobody, LostLetters, FileToOpen],
            // A prize and a loan for an old address of the user.
            vec![ToSomebodyElse, Offer(Prize)],
            vec![ToSomebodyElse, LinkElsewhere, Offer(Loan)],
            // Strangers under a common name or subject.
            vec![LikeMarked, LinkElsewhere, AnswersElsewhere, FileToOpen],
            vec![ToSomebodyElse, OnlyPictures, Offer(Sale)],
        ] {
            assert!(!are_enough(&signs), "{signs:?}");
        }
    }

    #[test]
    fn what_only_spam_has_together_is_enough() {
        for signs in [
            vec![RandomAddress, OnlyPictures],
            vec![RandomAddress, LinkToOpen],
            vec![RandomAddress, LinkElsewhere, Offer(ParcelFee)],
            vec![ToNobody, AnswersElsewhere, LostLetters, Offer(AdvanceFee)],
            vec![ToNobody, FileToOpen, Offer(Invoice)],
            vec![ToSomebodyElse, OnlyPictures, UnrelatedName],
            vec![ToSomebodyElse, OnlyPictures, Offer(Gambling)],
            vec![PosesAsYou, Wallet, Offer(Blackmail)],
            vec![PosesAsYou, LinkElsewhere, Offer(AccountTrap)],
            vec![AnswersElsewhere, Offer(Inheritance)],
            vec![LikeMarked, OnlyPictures],
        ] {
            assert!(are_enough(&signs), "{signs:?}");
        }
    }
}
