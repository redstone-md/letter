//! What speaks for spam, in the user's language.

use letter_attention::{Offer, SpamSign};
use rust_i18n::t;

pub(super) fn sign_words(sign: SpamSign) -> String {
    t!(sign_key(sign)).into_owned()
}

fn sign_key(sign: SpamSign) -> &'static str {
    match sign {
        SpamSign::ToSomebodyElse => "reason.spam_sign.to_somebody_else",
        SpamSign::ToNobody => "reason.spam_sign.to_nobody",
        SpamSign::RandomAddress => "reason.spam_sign.random_address",
        SpamSign::UnrelatedName => "reason.spam_sign.unrelated_name",
        SpamSign::AnswersElsewhere => "reason.spam_sign.answers_elsewhere",
        SpamSign::PosesAsYou => "reason.spam_sign.poses_as_you",
        SpamSign::PrivateMailbox => "reason.spam_sign.private_mailbox",
        SpamSign::OnlyPictures => "reason.spam_sign.only_pictures",
        SpamSign::LinkElsewhere => "reason.spam_sign.link_elsewhere",
        SpamSign::LinkToOpen => "reason.spam_sign.link_to_open",
        SpamSign::LostLetters => "reason.spam_sign.lost_letters",
        SpamSign::Wallet => "reason.spam_sign.wallet",
        SpamSign::FileToOpen => "reason.spam_sign.file_to_open",
        SpamSign::LikeSpam => "reason.spam_sign.like_spam",
        SpamSign::LikeMarked => "reason.spam_sign.like_marked",
        SpamSign::Offer(offer) => offer_key(offer),
    }
}

fn offer_key(offer: Offer) -> &'static str {
    match offer {
        Offer::AdvanceFee => "reason.offer.advance_fee",
        Offer::Prize => "reason.offer.prize",
        Offer::Inheritance => "reason.offer.inheritance",
        Offer::Loan => "reason.offer.loan",
        Offer::EasyGain => "reason.offer.easy_gain",
        Offer::Blackmail => "reason.offer.blackmail",
        Offer::AccountTrap => "reason.offer.account_trap",
        Offer::ParcelFee => "reason.offer.parcel_fee",
        Offer::Invoice => "reason.offer.invoice",
        Offer::Ranking => "reason.offer.ranking",
        Offer::Medicine => "reason.offer.medicine",
        Offer::Dating => "reason.offer.dating",
        Offer::Gambling => "reason.offer.gambling",
        Offer::Sale => "reason.offer.sale",
    }
}

#[cfg(test)]
mod tests {
    use letter_language::Texts;
    use rust_i18n::Backend;

    use super::*;

    #[test]
    fn every_sign_has_words() {
        use SpamSign::*;
        let signs = [
            ToSomebodyElse,
            ToNobody,
            RandomAddress,
            UnrelatedName,
            AnswersElsewhere,
            PosesAsYou,
            PrivateMailbox,
            OnlyPictures,
            LinkElsewhere,
            LinkToOpen,
            LostLetters,
            Wallet,
            FileToOpen,
            LikeSpam,
            LikeMarked,
        ];
        let offers = super::Offer::ALL.map(SpamSign::Offer);
        for sign in signs.into_iter().chain(offers) {
            assert!(Texts.translate("en", sign_key(sign)).is_some(), "{sign:?}");
        }
    }
}
