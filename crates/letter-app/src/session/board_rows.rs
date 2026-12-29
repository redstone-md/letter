//! What Now, Unclear and Later show (section 7): typed, without a word of the
//! interface in it.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_attention::{AnswerWay, CaseId, ClosedBy, MessageKey, OwnObject, Party, Quote, Reason};
use letter_core::Place;
use letter_mail::{Arrival, MessageId, PlaceCount};

use super::{
    unclear_rows::Unclear,
    waiting_rows::{AskedRow, LaterRow},
};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Board {
    /// Mail that is here and was not judged yet.
    pub waiting: u64,
    /// Open cases in the order of section 7.1.
    pub needs_me: Vec<CaseRow>,
    /// Closed by the other side since midnight, shown dimmed.
    pub closed_by_them: Vec<CaseRow>,
    pub unclear: Unclear,
    pub people: People,
    /// The nearest date first.
    pub later: Vec<LaterRow>,
    /// Own questions without an answer for more than 3 working days.
    pub asked: Vec<AskedRow>,
    pub day: DaySummary,
    /// Every received message by place, in the order of `Place::ALL`.
    pub places: Vec<PlaceCount>,
    pub unread: UnreadPile,
    /// Nothing is missing after this date in any mailbox. `None` while that is
    /// not known, or when everything was read.
    pub read_back_to: Option<DateTime<Utc>>,
}

/// Unread mail as a whole by account, without spam.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UnreadPile {
    pub total: HashMap<AccountId, u64>,
    /// Of it, what came before the start date and stands on no line
    /// of the board. Empty while no start date counts.
    pub older: HashMap<AccountId, u64>,
}

/// One open or lately closed case.
#[derive(Debug, Clone, PartialEq)]
pub struct CaseRow {
    pub id: CaseId,
    pub party: Party,
    /// The visible name of the other side.
    pub who: String,
    pub title: String,
    /// The account that will answer.
    pub account: AccountId,
    /// Every account that holds mail of it.
    pub accounts: Vec<AccountId>,
    pub due: DueTime,
    /// The date may be shown as hours that run out: its sender is proven and
    /// known, or the user set it.
    pub has_countdown: bool,
    /// Words of a mail with their place in it. A case may hold several mails:
    /// it is the one of `messages` that has these words at this place.
    pub consequence: Option<Quote>,
    /// The sentence the date was read from.
    pub due_quote: Option<Quote>,
    pub answer_way: AnswerWay,
    /// The address of their panel, as the user saved it. Never from a mail.
    pub panel: Option<String>,
    pub case_number: Option<String>,
    pub objects: Vec<OwnObject>,
    /// The strongest first, with their places in the mail.
    pub reasons: Vec<Reason>,
    /// The other side says that it is closed; Letter was not sure.
    pub is_said_closed: bool,
    pub closed: Option<(DateTime<Utc>, ClosedBy)>,
    /// Set while it stands here because "Later" ended.
    pub came_back: Option<CameBack>,
    pub opened_at: DateTime<Utc>,
    pub last_news_at: DateTime<Utc>,
    /// When the user wrote to them after that.
    pub answered_at: Option<DateTime<Utc>>,
    /// Its messages that are here, oldest first.
    pub messages: Vec<MessageId>,
    /// All of them, here or not.
    pub keys: Vec<MessageKey>,
    /// One of them was not opened yet.
    pub is_unread: bool,
    /// Old mail that was read only now brought it here.
    pub is_just_found: bool,
    /// Its time is over and nobody wrote since. Now folds these.
    pub is_old: bool,
}

/// "You asked for it today", or "No answer since Tue" (section 7.10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameBack {
    pub at: DateTime<Utc>,
    pub put_away_at: DateTime<Utc>,
    pub why: CameBackWhy,
    /// What the user wrote for this moment; may be empty.
    pub note: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameBackWhy {
    /// The date the user chose has come.
    Date,
    /// The date has come, and nobody had answered.
    NoAnswer,
    Answer,
}

/// Until when, as a row shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DueTime {
    Passed(DateTime<Utc>),
    /// Ahead; `is_uncertain` stands for a date with two readings or an
    /// uncertain arrival.
    At {
        at: DateTime<Utc>,
        is_uncertain: bool,
    },
    /// The mail names a date that Letter did not understand.
    NotUnderstood,
    /// No date, but a loss is stated: it counts as today.
    Today,
    /// The same, but it was stated on an earlier day.
    Said(DateTime<Utc>),
    /// The answer you waited for.
    Awaited,
    None,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Unclear {
    /// How many mails stand there; always exact.
    pub total: u64,
    /// Rows and folded groups: those that name a loss or a date, then the
    /// others, the newest first.
    pub entries: Vec<UnclearEntry>,
    /// The date of the oldest one that was looked at.
    pub oldest: Option<DateTime<Utc>>,
    /// Lines of it that Now and the first look show.
    pub shown: usize,
}

impl Unclear {
    pub fn on_now(&self) -> impl Iterator<Item = &UnclearEntry> {
        self.entries.iter().take(self.shown)
    }

    /// Mails that name a loss or a date.
    pub fn pressing(&self) -> u64 {
        self.count(UnclearRow::is_pressing)
    }

    /// Those of them whose sender is not confirmed.
    pub fn unconfirmed(&self) -> u64 {
        use ReasonValue::{SenderContradicted, SenderNotConfirmed};
        let is_doubt = |it: &Reason| matches!(it.value, SenderNotConfirmed | SenderContradicted);
        self.count(|row| row.is_pressing() && row.reasons.iter().any(is_doubt))
    }

    fn count(&self, is_meant: impl Fn(&UnclearRow) -> bool) -> u64 {
        let rows = self.entries.iter().flat_map(|entry| &entry.rows);
        rows.filter(|row| is_meant(row)).count() as u64
    }
}

impl UnclearEntry {
    /// Whether one press may settle all its mails. Never where one of them
    /// names a loss or a date: each of those is looked at.
    pub fn can_be_finished(&self) -> bool {
        self.rows.len() > 1 && !self.is_pressing()
    }

    pub fn is_pressing(&self) -> bool {
        self.rows.iter().any(UnclearRow::is_pressing)
    }
}

impl UnclearRow {
    /// It names a loss or a date, and only its sender or a detail is doubtful.
    pub fn is_pressing(&self) -> bool {
        let mut reasons = self.reasons.iter();
        reasons.any(|reason| matches!(reason.rule, Rule::Loss | Rule::DateAndRequest))
    }
}

/// One line. Rows that belong together are folded.
#[derive(Debug, Clone, PartialEq)]
pub struct UnclearEntry {
    /// `None` for a row that stands alone.
    pub group: Option<UnclearGroup>,
    /// Never empty, the newest first.
    pub rows: Vec<UnclearRow>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UnclearRow {
    /// Nobody can say yet whether the user ever wrote to the sender.
    pub awaits_sent: bool,
    pub id: MessageId,
    pub key: MessageKey,
    pub account: AccountId,
    /// The visible name, or the address when there is none.
    pub who: String,
    pub address: String,
    pub subject: String,
    pub preview: String,
    pub at: DateTime<Utc>,
    pub is_read: bool,
    /// The first date it names that may be meant for the user.
    pub due: Option<DateTime<Utc>>,
    /// Why it is not clear. Empty while it waits for its analysis.
    pub reasons: Vec<Reason>,
    /// When the user wrote to them after it.
    pub answered_at: Option<DateTime<Utc>>,
    /// Another program deleted it unread. Letter still has it.
    pub is_deleted_elsewhere: bool,
}

/// "3 new: Petr N., J. Novak · 1 read, not answered".
#[derive(Debug, Clone, Default, PartialEq)]
pub struct People {
    /// Unread ordinary mail from known people, one row for each conversation.
    pub new: Vec<PersonRow>,
    /// Read yesterday and not answered; back for one day.
    pub not_answered: Vec<PersonRow>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PersonRow {
    /// The newest mail of the conversation.
    pub id: MessageId,
    pub key: MessageKey,
    pub account: AccountId,
    pub who: String,
    pub subject: String,
    pub at: DateTime<Utc>,
}

/// Everything received since the evening before.
#[derive(Debug, Clone, PartialEq)]
pub struct DaySummary {
    pub since: DateTime<Utc>,
    /// The oldest first.
    pub mails: Vec<Arrival>,
}

impl DaySummary {
    /// Counted from the mails themselves, so the numbers always add up.
    pub fn count(&self, place: Place) -> u64 {
        self.mails.iter().filter(|mail| mail.place == place).count() as u64
    }
}

impl Default for DaySummary {
    fn default() -> Self {
        Self {
            since: DateTime::UNIX_EPOCH,
            mails: Vec::new(),
        }
    }
}

#[cfg(test)]
impl CaseRow {
    /// A case of Host Nord with nothing in it, as a start for tests.
    pub fn sample(id: i64) -> Self {
        Self {
            id: CaseId(id),
            party: Party::Organisation(letter_attention::OrganisationId::new("host.example")),
            who: String::new(),
            title: String::new(),
            account: AccountId::from_address("ops@example.com"),
            accounts: Vec::new(),
            due: DueTime::None,
            has_countdown: false,
            consequence: None,
            due_quote: None,
            answer_way: AnswerWay::Mail,
            panel: None,
            case_number: None,
            objects: Vec::new(),
            reasons: Vec::new(),
            is_said_closed: false,
            closed: None,
            came_back: None,
            opened_at: Utc::now(),
            last_news_at: Utc::now(),
            answered_at: None,
            messages: Vec::new(),
            keys: Vec::new(),
            is_unread: false,
            is_just_found: false,
            is_old: false,
        }
    }
}
