//! What stands on Unclear, as Now and its own page show it.

use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_attention::{MessageKey, Reason, ReasonValue, Rule, TextKey, UnclearGroup};
use letter_mail::MessageId;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Unclear {
    /// How many mails stand there; always exact.
    pub total: u64,
    /// Those of them whose text is not here yet. Nobody can decide about a
    /// subject alone, so they are no entries but a number.
    pub loading: u64,
    /// Rows and folded groups: those that name a loss or a date, then the
    /// others, the newest first.
    pub entries: Vec<UnclearEntry>,
    /// The date of the oldest one that was looked at.
    pub oldest: Option<DateTime<Utc>>,
    /// Lines of it that Now and the first look show.
    pub shown: usize,
}

impl Unclear {
    /// Mails that can be decided about.
    pub fn ready(&self) -> u64 {
        self.total.saturating_sub(self.loading)
    }

    pub fn on_now(&self) -> impl Iterator<Item = &UnclearEntry> {
        self.entries.iter().take(self.shown)
    }

    /// Mails that name a loss or a date.
    pub fn pressing(&self) -> u64 {
        self.count(UnclearRow::is_pressing)
    }

    /// Those of them whose sender is not confirmed.
    pub fn unconfirmed(&self) -> u64 {
        self.count(|row| row.is_pressing() && row.is_doubted())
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

    /// What a sender that matters writes for the first time, such as a warning
    /// of a machine of the user. Many of those are never confirmed.
    pub fn is_news_of_known(&self) -> bool {
        let has = |value: &ReasonValue| self.reasons.iter().any(|it| it.value == *value);
        let is_new =
            |it: &Reason| it.rule == Rule::NewText && it.value == ReasonValue::NeverSentBefore;
        self.reasons.iter().any(is_new) && !has(&ReasonValue::SenderContradicted)
    }

    /// Nothing is known against its sender, and it is no advertisement.
    pub fn is_confirmed(&self) -> bool {
        let is_bulk = |it: &Reason| it.value == ReasonValue::UrgentBulk;
        !self.reasons.is_empty() && !self.is_doubted() && !self.reasons.iter().any(is_bulk)
    }

    fn is_doubted(&self) -> bool {
        use ReasonValue::{SenderContradicted, SenderNotConfirmed};
        let is_doubt = |it: &Reason| matches!(it.value, SenderNotConfirmed | SenderContradicted);
        self.reasons.iter().any(is_doubt)
    }

    /// How far down a guess stands among others: what is unlike all earlier mail
    /// of this sender can be checked, the small reader is often wrong.
    pub(super) fn guess(&self) -> Option<u8> {
        let of = |reason: &Reason| match reason.rule {
            Rule::OddFigure | Rule::NewAddress => Some(0),
            Rule::SecondOpinion => Some(1),
            _ => None,
        };
        let guesses = self.reasons.iter().filter_map(of);
        guesses.min().filter(|_| self.is_confirmed())
    }

    /// It asks, quotes something worth a look or is the first of its kind from
    /// a sender that matters.
    pub(super) fn says_something_new(&self) -> bool {
        self.reasons.iter().any(|reason| match reason.value {
            ReasonValue::AsksQuestion | ReasonValue::Quote(_) => true,
            ReasonValue::NeverSentBefore => reason.rule == Rule::NewText,
            _ => false,
        })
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
    /// The same for every mail that says the same; `None` when not all of it
    /// was read.
    pub text: Option<TextKey>,
    /// Another program deleted it unread. Letter still has it.
    pub is_deleted_elsewhere: bool,
}
