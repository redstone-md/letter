//! The state behind Now, Unclear and Later (section 7).

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use chrono::{DateTime, NaiveDate, Utc};
use gpui::Task;
use letter_attention::{CaseId, ReturnItem};
use letter_mail::MessageId;

pub use super::board_rows::{
    Board, CameBack, CameBackWhy, CaseRow, DaySummary, DueTime, People, PersonRow, UnreadPile,
};
pub use super::unclear_rows::{Unclear, UnclearEntry, UnclearRow};
pub use super::waiting_rows::{AskedRow, LaterRow};
use super::{doing::Judging, now_list::Kind};
use crate::app::triage::Balance;

/// The state behind the attention pages. `Session::attention`.
pub struct AttentionState {
    /// Replaced as a whole when something changed. Empty until the first
    /// reading, which `is_read` tells from "nothing needs me".
    pub board: Arc<Board>,
    /// The board whose rows are on the screen, as it was at `laid_at`. It says
    /// which rows there are and in what order, `board` what is true.
    pub laid: Arc<Board>,
    pub(super) laid_at: DateTime<Utc>,
    pub is_read: bool,
    /// The last reading failed: what stands there may be out of date.
    pub is_unreadable: bool,
    /// How many commands were written down or taken back so far.
    pub decided: usize,
    /// The result of the last comparison of mail and places.
    pub balance: Balance,
    /// Mails that are judged right now.
    pub judging: Judging,
    /// Letter was not running from then until `started_at`.
    pub closed_since: Option<DateTime<Utc>>,
    pub started_at: DateTime<Utc>,
    /// The item that keys act on, on Now and the pages below it.
    pub cursor: Option<ReturnItem>,
    /// Where the cursor stood when its item went away by itself.
    pub(super) lost_at: usize,
    /// An item that is taken back; the cursor goes to it.
    pub(super) returning: Option<ReturnItem>,
    /// The sheet that lies above the page.
    pub asking: Option<Asking>,
    /// Items that a command took away before it is written down.
    pub(super) leaving: HashSet<ReturnItem>,
    /// Everything that a decision made here reached. When such an item leaves
    /// the page, nobody else took it away.
    pub(super) reached: HashSet<ReturnItem>,
    /// The first look shows every case, not only the first ones.
    pub shows_all_found: bool,
    /// Kinds of repeated alerts that Now shows one by one.
    pub(super) unfolded: Vec<Kind>,
    /// Now shows the old remains as well.
    pub shows_old_cases: bool,
    /// Cases that old mail brought here, and when that was.
    pub(super) found: HashMap<CaseId, DateTime<Utc>>,
    /// The start date of the board that is shown.
    pub(super) counted_from: Option<NaiveDate>,
    pub(super) reloading: Option<Task<()>>,
    /// Waits for the next moment at which time alone changes the board.
    pub(super) clock: Option<Task<()>>,
}

/// What a sheet above the page asks or explains.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asking {
    /// Until when it shall be put away.
    UntilWhen(ReturnItem),
    /// The same for several ticked mails. There is at least one.
    UntilWhenAll(Vec<(ReturnItem, Vec<MessageId>)>),
    /// The right date of a case.
    WhichDate(ReturnItem),
    /// Why it stands where it stands.
    Why(ReturnItem),
}

impl Asking {
    pub fn item(&self) -> &ReturnItem {
        match self {
            Self::UntilWhen(item) | Self::WhichDate(item) | Self::Why(item) => item,
            Self::UntilWhenAll(ticked) => &ticked[0].0,
        }
    }
}

impl Default for AttentionState {
    fn default() -> Self {
        Self {
            board: Arc::default(),
            laid: Arc::default(),
            laid_at: Utc::now(),
            is_read: false,
            decided: 0,
            balance: Balance::default(),
            judging: Judging::default(),
            closed_since: None,
            started_at: Utc::now(),
            cursor: None,
            lost_at: 0,
            returning: None,
            asking: None,
            is_unreadable: false,
            leaving: HashSet::new(),
            reached: HashSet::new(),
            shows_all_found: false,
            unfolded: Vec::new(),
            shows_old_cases: false,
            found: HashMap::new(),
            counted_from: None,
            reloading: None,
            clock: None,
        }
    }
}
