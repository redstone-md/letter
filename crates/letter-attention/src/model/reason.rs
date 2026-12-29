use chrono::{DateTime, Utc};
use letter_core::{Gap, SectionKind, SourceRange, TextPart};
use serde::{Deserialize, Serialize};

use super::{decision::Act, parties::OwnObject};

/// One fact that explains a place. The interface turns it into a sentence in
/// the user's language; the rules never write text for the screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reason {
    pub rule: Rule,
    pub value: ReasonValue,
    /// The words that are marked in the mail. `None` only for facts that do
    /// not stand in it, such as "you wrote to her 14 times".
    pub source: Option<SourceRange>,
}

impl Reason {
    /// Its words stand in the subject.
    pub fn is_from_subject(&self) -> bool {
        self.source
            .is_some_and(|source| source.part == TextPart::Subject)
    }
}

/// Which rule spoke. R1 to R10 raise; the others explain the remaining steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    /// R1
    MyThread,
    /// R2
    Loss,
    /// R3
    DateAndRequest,
    /// R4
    KnownPerson,
    /// R5
    NewText,
    /// R6
    BrokenPattern,
    /// R7
    MyMailFailed,
    /// R8
    YourPins,
    /// R9
    Invitation,
    /// R10
    NotReadHere,
    /// The sender check moved the message to Unclear.
    Sender,
    /// It belongs to an open case.
    Case,
    /// A decision of the user, or why it did not apply.
    Decision,
    Spam,
    Ordinary,
    /// Nothing applied; the message is not understood.
    NotUnderstood,
    /// The `Quote` has a number unlike all that this sender had there before.
    OddFigure,
    /// The `Quote` is a mail address or a bank account of somebody else that
    /// this sender never named before.
    NewAddress,
    /// No rule spoke, but a sentence of it looks like news to act on. The
    /// `Quote` is that sentence.
    SecondOpinion,
    /// The words of its language may not judge alone, but the sender wrote the
    /// same before, but for names and values.
    UsualText,
    /// The words of its language may not judge alone, but the second reader sees
    /// nothing in it either.
    NothingSeen,
}

impl Rule {
    /// Whether it is one of R1 to R10, which no later step can lower.
    pub fn raises(self) -> bool {
        !matches!(
            self,
            Self::Sender
                | Self::Case
                | Self::Decision
                | Self::Spam
                | Self::Ordinary
                | Self::NotUnderstood
                | Self::UsualText
                | Self::NothingSeen
        ) && !self.is_guess()
    }

    /// Whether it speaks without knowing any word. It brings a mail to Unclear
    /// and never further.
    pub fn is_guess(self) -> bool {
        matches!(
            self,
            Self::OddFigure | Self::NewAddress | Self::SecondOpinion
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReasonValue {
    /// "the IP may be locked", for losses and dates.
    Quote(String),
    /// "Answer to your mail of 12 Dec."
    AnswerTo(DateTime<Utc>),
    AwaitedAnswer,
    /// "received, no answer yet"
    AutomaticAnswer,
    AsksQuestion,
    TimesWritten(u32),
    NeverSentBefore,
    /// "You have not decided about this text, 3rd time."
    Undecided {
        times: u32,
    },
    /// An incident without its end, in minutes.
    OpenFor {
        minutes: u32,
        usual: Option<u32>,
    },
    /// "started 14 times in an hour"
    Flapping {
        starts: u32,
    },
    /// Things of one organisation that are in trouble at the same time.
    ManyAtOnce {
        objects: u32,
    },
    /// The answer of the refusing server.
    NotDelivered(String),
    Names(OwnObject),
    Invitation(Option<DateTime<Utc>>),
    InvitationCancelled,
    NotRead(Gap),
    /// A date or a demand stands in a part that does not count.
    StandsIn(SectionKind),
    /// "name is known, sender not confirmed"
    SenderNotConfirmed,
    /// "Earlier mail was confirmed, this one is not."
    SenderContradicted,
    FirstMail,
    ForwardedByYou,
    /// This mailbox does not check senders.
    NoSenderCheck,
    /// Bulk mail with urgent words that did not count.
    UrgentBulk,
    FoundInSpam,
    JoinsCase,
    SaysClosed,
    YouDecided {
        act: Act,
        at: DateTime<Utc>,
        /// Mails with this text so far.
        alike: u32,
    },
    /// A decision exists, but the text differs from what was decided about.
    ChangedText,
    /// Words of earlier spam.
    SpamWords(Vec<String>),
    Newsletter,
    KnownOrganisation,
    /// Asks for nothing and names no date.
    AsksNothing,
    NotAnalysed,
    OtherLanguage,
}
