//! What Now, Unclear and Later show (section 7): typed, without a word of the
//! interface in it.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use chrono::{DateTime, Utc};
use gpui::Task;
use letter_accounts::AccountId;
use letter_attention::{
    AnswerWay, CaseId, ClosedBy, MessageKey, OwnObject, Party, Quote, Reason, ReturnItem,
    UnclearGroup,
};
use letter_mail::{MessageId, PlaceCount};
use tokio::sync::Mutex;

use crate::app::triage::{Balance, Receipt};

/// The state behind the attention pages. `Session::attention`.
pub struct AttentionState {
    /// Replaced as a whole when something changed. Empty until the first
    /// reading, which `is_read` tells from "nothing needs me".
    pub board: Arc<Board>,
    pub is_read: bool,
    /// The last command, which the bar names. Undo goes back through all.
    pub done: Vec<Receipt>,
    /// The result of the last comparison of mail and places.
    pub balance: Balance,
    /// Letter was not running from then until `started_at`.
    pub closed_since: Option<DateTime<Utc>>,
    pub started_at: DateTime<Utc>,
    /// Items that a command took away before it is written down.
    pub(super) leaving: HashSet<ReturnItem>,
    /// Numbers of the commands that are being carried out, the last one last.
    pub(super) running: Vec<u64>,
    /// Those of them that are taken back as soon as they are done.
    pub(super) recalled: HashSet<u64>,
    /// How many commands were given so far.
    pub(super) started: u64,
    /// One move on a server after another.
    pub(super) move_turns: HashMap<AccountId, Arc<Mutex<()>>>,
    pub(super) reloading: Option<Task<()>>,
    /// Waits for the next moment at which time alone changes the board.
    pub(super) clock: Option<Task<()>>,
}

impl Default for AttentionState {
    fn default() -> Self {
        Self {
            board: Arc::default(),
            is_read: false,
            done: Vec::new(),
            balance: Balance::default(),
            closed_since: None,
            started_at: Utc::now(),
            leaving: HashSet::new(),
            running: Vec::new(),
            recalled: HashSet::new(),
            started: 0,
            move_turns: HashMap::new(),
            reloading: None,
            clock: None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Board {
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
    /// Its messages that are here, oldest first.
    pub messages: Vec<MessageId>,
    /// All of them, here or not.
    pub keys: Vec<MessageKey>,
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
    /// The answer you waited for.
    Awaited,
    None,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Unclear {
    /// How many mails stand there; always exact.
    pub total: u64,
    /// Rows and folded groups, the newest first.
    pub entries: Vec<UnclearEntry>,
    /// The date of the oldest one that was looked at.
    pub oldest: Option<DateTime<Utc>>,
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
    /// Why it is not clear. Empty while it waits for its analysis.
    pub reasons: Vec<Reason>,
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

#[derive(Debug, Clone, PartialEq)]
pub struct LaterRow {
    pub item: ReturnItem,
    pub who: String,
    pub title: String,
    pub account: Option<AccountId>,
    /// The mail that opens with the row, when it is here.
    pub message: Option<MessageId>,
    pub until: DateTime<Utc>,
    /// It stands under "Until they answer".
    pub until_answer: bool,
    pub is_due_today: bool,
    pub put_away_at: DateTime<Utc>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AskedRow {
    pub id: MessageId,
    pub key: MessageKey,
    pub account: AccountId,
    /// Whom the question went to.
    pub to: String,
    pub subject: String,
    pub at: DateTime<Utc>,
}

/// "163 since yesterday 18:00".
#[derive(Debug, Clone, PartialEq)]
pub struct DaySummary {
    pub since: DateTime<Utc>,
    /// What came since then, in the order of `Place::ALL`.
    pub places: Vec<PlaceCount>,
}

impl Default for DaySummary {
    fn default() -> Self {
        Self {
            since: DateTime::UNIX_EPOCH,
            places: Vec::new(),
        }
    }
}

/// What may be said when nothing needs me (section 7.1). The first one that
/// applies, in this order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Claim {
    /// "2 messages have no place."
    BalanceOff { count: u64 },
    /// "Nothing in 11 mailboxes. uni was last checked on 3 May."
    NotRead {
        accounts: Vec<AccountId>,
        others: usize,
    },
    /// "Letter was closed from 23:10 to 08:40. Catching up, 3 of 12."
    WasClosed {
        from: DateTime<Utc>,
        to: DateTime<Utc>,
        read: usize,
        total: usize,
    },
    /// "Nothing found so far. History read back to March 2024, 41 %."
    HistoryIncomplete { read: u64, total: u64 },
    /// "Nothing certain. 4 unclear."
    NothingCertain { unclear: u64 },
    /// "Nothing needs an answer or a decision. All 12 mailboxes checked."
    Proved {
        mailboxes: usize,
        oldest: Option<DateTime<Utc>>,
        /// "Next: Thursday, certificate."
        next: Option<(DateTime<Utc>, String)>,
    },
}
