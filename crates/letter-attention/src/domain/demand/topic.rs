//! What the phrases of a pack are for.

use serde::Deserialize;

macro_rules! topics {
    ($($(#[$note:meta])* $name:ident),* $(,)?) => {
        /// The lists under `[words]`. `words/README.md` says what each one is
        /// for.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum Topic {
            $($(#[$note])* $name),*
        }

        impl Topic {
            pub const ALL: &[Self] = &[$(Self::$name),*];
        }
    };
}

topics! {
    Suspended,
    Closed,
    Expires,
    Abuse,
    Legal,
    Overdue,
    PaymentFailed,
    Demand,
    Request,
    Now,
    Core,
    Service,
    Mine,
    Other,
    NotNeeded,
    Offer,
    /// "New sign-in on Windows."
    SignIn,
    /// "If this was not you": whoever did it himself has nothing to do.
    NotYou,
    /// "If this was you, there is nothing to do."
    WasYou,
    /// "If not, change your password", right behind it.
    IfNot,
    /// "Something missing in your parcel?"
    MissingGoods,
    ServiceQuestion,
    Disclaimer,
    Advice,
    Promise,
    Delivery,
    Sale,
    AnswerMail,
    AnswerPanel,
    SeeFile,
    PointsElsewhere,
    Ended,
    Greeting,
    Farewell,
    Courtesy,
    Locked,
    InQuote,
    AsAsked,
    /// "Your key was leaked."
    Exposed,
    RenewsItself,
    /// "You don't have to do anything about it."
    NoAction,
    Condition,
    Receipt,
    ReceiptPromise,
    AutomaticReply,
    AutomaticNote,
    Absence,
    CaseLabel,
    ReplyPrefix,
    Within,
    Left,
    By,
    /// "By" behind its date: Hungarian "péntek-ig", Turkish "15 Ocak'a kadar".
    ByAfter,
    Ends,
    CalledOff,
    /// "Our new terms take effect on 7 January."
    TakesEffect,
    /// "You have at least 30 days."
    Granted,
    Today,
    Tomorrow,
    AfterTomorrow,
    DayEnd,
    WeekEnd,
    MonthEnd,
    YearEnd,
}

impl Topic {
    pub const COUNT: usize = Self::ALL.len();

    /// Whether a hit makes other hits worthless.
    pub fn takes_back(self) -> bool {
        matches!(
            self,
            Self::NotNeeded
                | Self::AsAsked
                | Self::Disclaimer
                | Self::Advice
                | Self::Offer
                | Self::Courtesy
        )
    }

    /// Whether a hit can close a case or take a mail out of sight. The words
    /// of a pack that may only raise mail do not count for these.
    pub fn calms(self) -> bool {
        matches!(
            self,
            Self::Ended
                | Self::RenewsItself
                | Self::NoAction
                | Self::Receipt
                | Self::ReceiptPromise
                | Self::AutomaticReply
                | Self::AutomaticNote
                | Self::Absence
        )
    }

    /// Whether a hit can make a loss or a demand worthless.
    pub fn lowers(self) -> bool {
        self.takes_back()
            || matches!(
                self,
                Self::Other
                    | Self::Promise
                    | Self::ServiceQuestion
                    | Self::MissingGoods
                    | Self::Delivery
                    | Self::Sale
                    | Self::TakesEffect
                    | Self::Granted
                    | Self::SignIn
                    | Self::NotYou
                    | Self::WasYou
                    | Self::IfNot
            )
    }

    /// Whether a pack can judge mail as ordinary without this list.
    pub fn is_optional(self) -> bool {
        matches!(
            self,
            Self::RenewsItself
                | Self::CalledOff
                | Self::ByAfter
                // Without them such mail only stays in sight more often.
                | Self::MissingGoods
                | Self::Exposed
                | Self::TakesEffect
                | Self::Granted
                | Self::SignIn
                | Self::NotYou
                | Self::WasYou
                | Self::IfNot
        )
    }
}
