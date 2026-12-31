//! `language.toml`: how a language is recognised and how far its pack is
//! trusted. All of them are read when Letter starts; the packs are not.

use serde::Deserialize;

use crate::model::language::Language;

/// What the words of a pack may decide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trust {
    /// The pack may only raise mail; everything else stays in sight, unless the
    /// sender writes it all the time, see `place::release`.
    Partial,
    /// Mail in which the pack finds nothing may pass as ordinary.
    Full,
}

/// How a date in figures is meant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DateOrder {
    #[default]
    DayFirst,
    /// "01/15" and "15/01": in English both are written.
    MonthOrDay,
    /// "01.15." after "2027.01.15."
    YearFirst,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Units {
    pub second: Vec<String>,
    pub minute: Vec<String>,
    pub hour: Vec<String>,
    pub day: Vec<String>,
}

/// "Your sign-in code is 482913". A `*` stands for any ending.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct CodeWords {
    /// "Code" in every form.
    pub code: Vec<String>,
    /// What makes it one for signing in: "sign-in", "one-time".
    pub sign_in: Vec<String>,
    /// Both in one word: "passcode", "Bestätigungscode".
    pub whole: Vec<String>,
    /// "PIN", "TAN": a code only where the mail speaks of signing in, because a
    /// card and a door have one too.
    pub pin: Vec<String>,
    /// How a language names a number that stands before the word: Turkish
    /// "482913 kodunu girin".
    pub behind: Vec<String>,
    /// "Password", "PIN".
    pub password: Vec<String>,
    /// "Your".
    pub your: Vec<String>,
    /// "Is".
    pub is: Vec<String>,
    /// What a code of another kind belongs to: a parcel, an article, a prize.
    pub other: Vec<String>,
    /// Where a parcel waits to be collected, and collecting it: "locker",
    /// "pick-up". Its code is good for days.
    pub pickup: Vec<String>,
    /// Where a voucher is shown: "checkout".
    pub till: Vec<String>,
    /// What it brings: "discount".
    pub discount: Vec<String>,
    /// What is done with it, in a sentence of its own: "show it", "with it".
    pub redeem: Vec<String>,
    /// "Access": a door has such a code as well as an account.
    pub access: Vec<String>,
    /// What has codes that are good for days: a hotel, a licence, a document, a
    /// survey. A sender may be called by such a word.
    pub lasting: Vec<String>,
    /// The same, but nobody's name: a stay, a meeting, an exam, a class. Beside
    /// the code it refuses even one that ends in minutes.
    pub event: Vec<String>,
    /// What only tells about a code: somebody signed in with it, it has expired,
    /// "call us and name it", "stops with code 50058".
    pub told: Vec<String>,
    /// Bringing a number to a page: "enter", "type".
    pub typing: Vec<String>,
    /// Where a number is brought to: "page", "app", "field".
    pub page: Vec<String>,
    /// How a bare number is called: "digits", and in the singular "number", which
    /// only counts right beside its verb, because a customer has a number too.
    pub digits: Vec<String>,
    pub number: Vec<String>,
    /// What may stand between a verb and its number: "please", "now".
    pub filler: Vec<String>,
    /// What people sign in to or register with: "account", "e-mail".
    pub account: Vec<String>,
    /// What else a mail asks to type or to count: "amount", "meter", "search".
    pub figure: Vec<String>,
    /// What has a number that people type to find it: a request, a case, the name
    /// of a user.
    pub record: Vec<String>,
    /// What says that a password is to be a new one: "reset", "choose", "forgot".
    pub renew: Vec<String>,
    /// "Card": its PIN is none to sign in with.
    pub card: Vec<String>,
    /// The words of a button that copies a code.
    pub copy: Vec<String>,
    /// "The code was sent to": the number behind it is no code.
    pub sent: Vec<String>,
    /// What says how long a code is good: "valid", "expires".
    pub valid: Vec<String>,
    /// What is done with a code: "sign in", "verify". Only believed right
    /// beside something that looks like a code.
    pub enter: Vec<String>,
    /// The whole words of a button that confirms an e-mail address: "verify
    /// email". "Confirm your address" alone may ask where a parcel goes.
    pub confirm_address: Vec<String>,
    /// The same without the address, which the subject then has to name.
    pub confirm: Vec<String>,
    /// A subject about one of these asks for something else: a delivery, an
    /// order, a payment.
    pub purchase: Vec<String>,
    /// A subject that frightens: "will be closed", "unusual activity".
    pub threat: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Head {
    pub name: String,
    pub trust: Trust,
    #[serde(default)]
    pub date_order: DateOrder,
    /// Languages no statistics can tell apart: their packs always run too.
    #[serde(default, deserialize_with = "Language::from_codes")]
    pub twins: Vec<Language>,
    /// Languages that a short text is easily taken for.
    #[serde(default, deserialize_with = "Language::from_codes")]
    pub relatives: Vec<Language>,
    /// A language that Letter does not know looks like this one, so a second
    /// opinion is asked before the pack may judge.
    #[serde(default)]
    pub has_lookalikes: bool,
    /// "5. Januar": nouns are written with a capital.
    #[serde(default)]
    pub capital_nouns: bool,
    /// Months and weekdays in every form that stands in a date. They are masked
    /// when two notices are compared, whatever language wrote them.
    #[serde(default)]
    pub months: Vec<String>,
    #[serde(default)]
    pub weekdays: Vec<String>,
    /// Every letter of the language outside a to z.
    pub letters: String,
    /// The most frequent words, the most frequent first.
    pub common: Vec<String>,
    /// Words of short business mail in which no frequent word may stand.
    #[serde(default)]
    pub mail: Vec<String>,
    /// What mail programs put before the subject of an answer or of a mail that
    /// is passed on, without the colon.
    #[serde(default)]
    pub prefixes: Vec<String>,
    /// Units of time in every form behind a number: "1 minute" and "9 minutes"
    /// are one wording when two notices are compared.
    #[serde(default)]
    pub units: Units,
    /// How a one-time code is named.
    #[serde(default)]
    pub code: CodeWords,
    /// What people answer in a word or two.
    #[serde(default)]
    pub answers: Vec<String>,
}
