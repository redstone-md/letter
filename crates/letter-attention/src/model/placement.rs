use letter_core::Place;
use serde::{Deserialize, Serialize};

use super::{
    alert::AlertRequest, approval::GateAnswer, case::CaseChange, parties::Party, reason::Reason,
    text::TextKey,
};

/// The answer of the rules for one message.
///
/// The program writes `case` to the `Ledger` first, then place and reasons to
/// `mail.db`, then `alert` to the `AlertBook`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placement {
    pub place: Place,
    /// The strongest first; never empty.
    pub reasons: Vec<Reason>,
    /// Of the rules that decided.
    pub rule_version: u32,
    pub case: CaseChange,
    /// What the message asks for. The program drops it for mail read from
    /// history, unless its case was never alerted.
    pub alert: Option<AlertRequest>,
    /// How rows of Unclear are folded together.
    pub group: Option<UnclearGroup>,
    /// What the quiet gate said; `None` when the user approved nothing of this
    /// sender.
    pub gate: Option<GateAnswer>,
}

/// Rows of Unclear that belong on one line. A row without a group stands
/// alone.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnclearGroup {
    /// Several copies of one undecided text.
    Text(TextKey),
    /// "Host Nord: 12 different notices, seen for the first time", while the
    /// history is short.
    FirstSeen(Party),
    /// "3 urgent mails, sender not confirmed", one line a day.
    UnconfirmedUrgent,
    /// "4 bulk mails use urgent words".
    UrgentBulk,
    /// "5 newsletters ask for something or are in another language", one line
    /// that disturbs nobody.
    BulkMail,
    NewPeople,
    NewServices,
    /// "6 mails of senders you know, nothing stands out": in a language whose
    /// words may not judge alone, when neither they nor the numbers, the habit
    /// of the sender or the second reader point to anything.
    Unnoticed,
    /// Such mail of people, and mail in which the second reader found
    /// something without being sure enough for a row of its own.
    Doubted,
}
