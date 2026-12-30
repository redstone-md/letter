use chrono::{DateTime, Utc};
use letter_accounts::AccountId;

use super::Chip;
use crate::domain::{
    folder::FolderRole,
    message::{MessageId, MessageSummary},
};

/// The first page of an answer, and what it leaves open.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SearchResults {
    /// The newest first. Of a message with copies in several folders, one copy
    /// that fits is shown.
    pub messages: Vec<MessageSummary>,
    /// All that were found, not only this page.
    pub total: u64,
    /// Counting ended at `total`, and there are more.
    pub has_more: bool,
    /// Each account that has at least one of those that were counted.
    pub accounts: Vec<AccountId>,
    /// Files whose names have every word, the newest first. Without a word,
    /// the files of the page when the query asks for files or pictures.
    pub files: Vec<FoundFile>,
    /// Words that found nothing as they were typed, and what was searched in
    /// their place.
    pub corrected: Vec<Correction>,
    /// Mail has each of these words, but none has all of them. Empty for any
    /// other answer.
    pub apart: Vec<String>,
    /// The words of the query as another keyboard layout would have written
    /// them. They find something and the query does not; it is for the user
    /// to take them.
    pub other_layout: Option<Vec<String>>,
    /// Without a result: the chip that removes most.
    pub obstacle: Option<Obstacle>,
    /// Words that were not searched, because the query has too many of them or
    /// they are too long.
    pub left_out: Vec<String>,
    /// What was searched of each account. One that is missing here has never
    /// been read.
    pub reach: Vec<SearchReach>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FoundFile {
    pub message: MessageId,
    /// The position that `MimeParser::attached_file` takes.
    pub index: usize,
    pub name: String,
    pub size: u64,
}

/// A word that was searched in other spellings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Correction {
    /// As it was typed.
    pub word: String,
    /// The closest first, in lowercase and without accents.
    pub instead: Vec<String>,
    /// Mail has the word, only not together with the others.
    pub is_known: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Obstacle {
    pub chip: Chip,
    /// So many messages are found without it, as far as they are counted.
    pub found_without: u64,
}

/// How much of an account a search can see. Contents of attached files are
/// never searched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchReach {
    pub account: AccountId,
    /// When the inbox was last compared with the server message by message.
    /// Whether later mail came in is known from `FolderHealth`.
    pub compared_at: Option<DateTime<Utc>>,
    /// Messages that the server has and this computer does not.
    pub missing: u64,
    /// Folders that were listed and never read to their end, or that could not
    /// be opened. What is missing in them is unknown.
    pub folders_not_compared: u64,
    /// The oldest message that is here.
    pub oldest: Option<DateTime<Utc>>,
    /// So many messages in folders of this kind have only subject, people and
    /// date here, most first.
    pub only_headers: Vec<(FolderRole, u64)>,
    /// Every later message has its text here and no earlier one does. `None`
    /// when no date parts them.
    pub texts_since: Option<DateTime<Utc>>,
    /// Messages of which only a part of the text is here.
    pub cut: u64,
    /// Messages that the server lists and cannot deliver.
    pub unreadable: u64,
    /// Messages whose type and content are not known yet. Counted only when
    /// the query asks for one of them.
    pub not_analysed: u64,
}

impl SearchReach {
    /// All messages of which only subject, people and date are here.
    pub fn without_text(&self) -> u64 {
        self.only_headers.iter().map(|(_, count)| count).sum()
    }

    /// Whether everything that was on the server at `compared_at` was searched.
    pub fn is_complete(&self) -> bool {
        self.compared_at.is_some()
            && [
                self.missing,
                self.folders_not_compared,
                self.without_text(),
                self.cut,
                self.unreadable,
                self.not_analysed,
            ] == [0; 6]
    }
}
