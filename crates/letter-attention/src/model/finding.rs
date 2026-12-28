use letter_core::{SectionKind, SourceRange};
use serde::{Deserialize, Serialize};

use super::{
    deadline::{AnswerWay, Deadline},
    parties::OwnObject,
};

/// Something the words of a mail say.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub what: What,
    /// The words themselves. No source, no value.
    pub source: SourceRange,
    /// Where they stand. Only what the sender wrote now counts for R1 to R9;
    /// the rest leads to R10. A forwarded block counts as new when there is
    /// little own text, and is then still marked as forwarded.
    pub section: SectionKind,
    /// False for a forwarded block or quote that only R10 may use.
    pub counts: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum What {
    /// A question mark outside quotes and signature.
    Question,
    /// A verb that asks: "please send", "пришлите".
    Request,
    /// Something is demanded: "we need your statement".
    Demand,
    Loss(Loss),
    Deadline(Deadline),
    CaseNumber(String),
    /// One of the user's own servers, addresses or domains.
    Names(OwnObject),
    AnswerWay(AnswerWay),
    /// Talk about something that already exists: "your server", "your account".
    /// Next to a loss it counts for bulk mail as well.
    ExistingService,
    /// "The ticket has been closed." With a condition or a future it is no
    /// ending.
    Ended {
        is_fact: bool,
    },
    /// Beside such an ending the mail says something else: the first words that
    /// are neither courtesy nor the ending itself.
    SaysMore,
    /// The content stands in an attachment.
    SeeFile,
    /// The mail only points to a panel or a page.
    PointsElsewhere,
    /// The answers stand between the lines of the quotation.
    SeeQuote,
    /// A day that lies ahead, or a cancellation the user asked for: too little
    /// to raise a mail, too much to call it ordinary.
    Notable,
    /// Words of a loss that the mail itself takes back: a quoted headline, or
    /// a fault marked as over. They open no case, and the mail stays in sight.
    Withdrawn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Loss {
    Suspended,
    Closed,
    Expires,
    Abuse,
    Legal,
    Overdue,
    PaymentFailed,
    /// A log or a report of a machine says that its work failed.
    Fault,
}

/// Mail that a machine sent in answer. It never ends a wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutomaticAnswer {
    /// "We have received your request."
    Receipt,
    /// Out of office.
    Absence,
    Other,
}

/// The languages whose rules Letter has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    Russian,
    Ukrainian,
    Czech,
    English,
}
