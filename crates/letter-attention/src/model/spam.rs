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
    /// The same, but some rare name might look like it.
    OddAddress,
    /// Answers go to another organisation.
    AnswersElsewhere,
    /// It says to come from the user or from his server.
    PosesAsYou,
    /// Business is offered from an address at a public mail provider.
    PrivateMailbox,
    /// Pictures with links and next to no text.
    OnlyPictures,
    /// All links lead to domains that are not the sender's.
    LinkElsewhere,
    /// Any link, in a mail from a random address.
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

/// Signs of one family have one cause, so together they count as one witness.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Family {
    Address,
    Structure,
    Content,
}

/// From here on a mail of a stranger is spam.
const ENOUGH: u32 = 4;

impl SpamSign {
    pub(crate) const fn family(self) -> Family {
        match self {
            Self::ToSomebodyElse
            | Self::ToNobody
            | Self::RandomAddress
            | Self::OddAddress
            | Self::AnswersElsewhere
            | Self::PosesAsYou
            | Self::PrivateMailbox => Family::Address,
            Self::OnlyPictures
            | Self::LinkElsewhere
            | Self::LinkToOpen
            | Self::LostLetters
            | Self::Wallet
            | Self::FileToOpen => Family::Structure,
            Self::Offer(_) | Self::LikeSpam | Self::LikeMarked => Family::Content,
        }
    }

    pub(crate) const fn weight(self) -> u32 {
        match self {
            Self::RandomAddress | Self::LikeMarked => 3,
            Self::ToSomebodyElse | Self::ToNobody | Self::PrivateMailbox => 2,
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

/// Whether signs of several families together are enough.
pub(crate) fn are_enough(signs: &[SpamSign]) -> bool {
    use SpamSign::*;
    let has = |sign: SpamSign| signs.contains(&sign);
    let of = |family: Family| signs.iter().filter(move |sign| sign.family() == family);
    let content = of(Family::Content).map(|sign| sign.weight()).max();
    let content = content.unwrap_or(0);
    let shape: u32 = of(Family::Structure).map(|sign| sign.weight()).sum();

    let is_mass_mail = has(ToNobody) && has(LostLetters);
    let leads_from_nowhere = has(RandomAddress)
        && [OnlyPictures, LinkElsewhere, LinkToOpen, Wallet]
            .map(has)
            .contains(&true);
    // Contact forms and shops have answers and links that lead elsewhere, too.
    let is_telling = content > 0 || is_mass_mail || leads_from_nowhere || has(ToSomebodyElse);
    // The advert of a real shop for an address the user gave up long ago.
    let is_advert = content == 0 || has(Offer(self::Offer::Sale));
    let is_old_advert =
        is_advert && of(Family::Address).all(|sign| *sign == ToSomebodyElse) && !has(LostLetters);

    let address: u32 = of(Family::Address)
        .filter(|sign| content > 0 || is_mass_mail || **sign != AnswersElsewhere)
        .map(|sign| sign.weight())
        .sum();
    let families = [address, shape, content];
    is_telling
        && !is_old_advert
        && families.iter().filter(|it| **it > 0).count() >= 2
        && address + shape + content >= ENOUGH
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_family_alone_is_never_enough() {
        use SpamSign::*;

        assert!(!are_enough(&[ToSomebodyElse, RandomAddress, PosesAsYou]));
        assert!(!are_enough(&[
            Offer(super::Offer::Gambling),
            LikeSpam,
            LikeMarked
        ]));
        assert!(!are_enough(&[
            PosesAsYou,
            AnswersElsewhere,
            LinkElsewhere,
            LostLetters
        ]));
        assert!(!are_enough(&[
            ToSomebodyElse,
            AnswersElsewhere,
            LinkElsewhere
        ]));
        assert!(!are_enough(&[
            ToSomebodyElse,
            OnlyPictures,
            LinkElsewhere,
            Offer(super::Offer::Sale)
        ]));
        assert!(are_enough(&[RandomAddress, LinkToOpen]));
        assert!(are_enough(&[ToNobody, AnswersElsewhere, LostLetters]));
        assert!(are_enough(&[ToSomebodyElse, OddAddress, OnlyPictures]));
        assert!(are_enough(&[LikeMarked, OnlyPictures]));
    }
}
