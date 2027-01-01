use chrono::{DateTime, NaiveTime, Utc};
use chrono_tz::Tz;
use letter_core::{AccountId, AddressPattern, Arrival, MessageContent, MessageKey, SignatureCheck};

/// Everything the rules may look at for one message.
///
/// What other mail showed before is not in here: it is asked through `History`
/// with `Evidence::seen_from`, so that a message read late is judged by what
/// was known when it arrived.
#[derive(Debug, Clone, PartialEq)]
pub struct Evidence {
    pub key: MessageKey,
    /// Headers, received lines, displayed alternatives, attachments, calendar
    /// parts, and what was not read.
    pub content: MessageContent,
    pub arrival: Arrival,
    pub found_in: FoundIn,
    /// The user wrote it. Such a message gets no place of its own, but it
    /// teaches the history and may settle a case.
    pub is_outgoing: bool,
    pub receiver: Receiver,
    pub thread: Thread,
    /// The check on this computer; `None` when it is off for the account.
    pub signatures: Option<Vec<SignatureCheck>>,
    pub spam: SpamOpinion,
}

impl Evidence {
    pub fn account(&self) -> &AccountId {
        self.key.account()
    }

    /// The moment to ask the history about. Mail without any date is judged by
    /// everything known.
    pub fn seen_from(&self) -> DateTime<Utc> {
        self.arrival
            .at
            .or(self.content.written_at)
            .unwrap_or(DateTime::<Utc>::MAX_UTC)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FoundIn {
    Inbox,
    /// The provider's spam folder. A raise rule still places the message, with
    /// the reason "found in spam".
    Spam,
    Sent,
    Other,
}

/// What Letter knows about the mailbox and its owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receiver {
    /// *My addresses* of every account, the receiving one first.
    pub own_addresses: Vec<AddressPattern>,
    /// Addresses that forward the owner's mail, lowercase.
    pub forwarders: Vec<String>,
    /// Other addresses that mail of people the user knows came in under,
    /// lowercase. They are his, though he never said so.
    pub reached_under: Vec<String>,
    /// The IMAP host, which tells the provider.
    pub imap_host: String,
    /// Names under which the server of this mailbox signs its results, as far
    /// as they were learnt or set. Known providers are added by the rules.
    pub result_servers: Vec<String>,
    /// This server writes no results, so relation comes from the route.
    pub has_no_results: bool,
    pub time_zone: Tz,
    /// Reminders for "by Friday" aim at this time.
    pub end_of_work: NaiveTime,
}

impl Receiver {
    pub fn is_mine(&self, email: &str) -> bool {
        self.own_addresses.iter().any(|own| own.matches(email))
    }
}

/// Other mail of the same thread.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Thread {
    /// The newest message of the user that this one answers.
    pub answers: Option<SentMail>,
    /// Every known message of the thread in this account, oldest first.
    pub members: Vec<MessageKey>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentMail {
    pub key: MessageKey,
    pub sent_at: DateTime<Utc>,
}

/// The verdict of the trained filter. Its words are a weak witness: they never
/// decide without a sign of another kind.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpamOpinion {
    pub is_spam: bool,
    /// The words that weighed most, for "looks like earlier spam".
    pub words: Vec<String>,
    /// The user called a mail with this name of the sender or this subject
    /// spam.
    pub is_like_marked: bool,
}
