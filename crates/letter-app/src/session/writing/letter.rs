use std::{path::PathBuf, sync::Arc};

use letter_accounts::AccountId;
use letter_attention::MessageKey;
use letter_mail::{Draft, DraftFile, DraftFileRole, SendPlan, StoredDraft};

/// A letter as its editor shows it.
#[derive(Debug, Clone)]
pub struct Letter {
    pub account: AccountId,
    /// The message it answers or forwards.
    pub answers: Option<MessageKey>,
    /// Without files and pictures, which stand in `files`.
    pub draft: Draft,
    pub files: Vec<LetterFile>,
    /// What to do once the letter is out, see `NewOutgoing::follow_up`.
    pub follow_up: Option<String>,
    /// "Send later". `None` when it goes out at once.
    pub plan: Option<SendPlan>,
}

/// A file or a picture of a letter. It is copied when the letter is saved, so
/// what happens to the file later changes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LetterFile {
    /// Chosen by the user and not read yet.
    OnDisk(PathBuf),
    Kept(Arc<DraftFile>),
}

impl LetterFile {
    /// Whether it stands among the attachments. Pictures inside the text do not.
    pub fn is_attached(&self) -> bool {
        match self {
            Self::OnDisk(_) => true,
            Self::Kept(file) => file.role == DraftFileRole::Attached,
        }
    }
}

impl Letter {
    pub fn from_stored(stored: StoredDraft) -> Self {
        let mut draft = stored.content;
        let files = draft.take_files().into_iter();
        Self {
            account: stored.account,
            answers: stored.answers,
            files: files.map(|file| LetterFile::Kept(Arc::new(file))).collect(),
            draft,
            follow_up: None,
            plan: None,
        }
    }

    /// Moves everybody to the blind copies, so that nobody sees the others.
    pub fn hide_recipients(&mut self) {
        let draft = &mut self.draft;
        draft.bcc.append(&mut draft.to);
        draft.bcc.append(&mut draft.cc);
    }

    /// Whether nothing was changed since: an address, a word, a file.
    pub fn says_the_same(&self, other: &Self) -> bool {
        let (one, two) = (&self.draft, &other.draft);
        let is_same_text = |one: &str, two: &str| one.trim() == two.trim();
        one.to == two.to
            && one.cc == two.cc
            && one.bcc == two.bcc
            && is_same_text(&one.subject, &two.subject)
            && is_same_text(&one.body, &two.body)
            && one.signature == two.signature
            && one.original == two.original
            && self.files == other.files
    }

    /// Nobody wrote anything. Of an answer the head is filled in already.
    pub fn is_blank(&self) -> bool {
        let draft = &self.draft;
        let has_head = draft.recipients().next().is_some() || !draft.subject.trim().is_empty();
        draft.body.trim().is_empty()
            && !self.files.iter().any(LetterFile::is_attached)
            && (self.answers.is_some() || draft.original.is_none() && !has_head)
    }
}

#[cfg(test)]
mod tests {
    use letter_mail::Address;

    use super::*;

    #[test]
    fn a_filled_in_head_makes_no_answer() {
        let mut letter = Letter {
            account: AccountId::from_address("me@example.com"),
            answers: None,
            draft: Draft {
                to: Address::parse_list("eva@example.com"),
                ..Draft::default()
            },
            files: Vec::new(),
            follow_up: None,
            plan: None,
        };
        assert!(!letter.is_blank(), "somebody typed the address");

        letter.answers = Some(MessageKey::gmail(letter.account.clone(), 1));
        assert!(letter.is_blank());

        letter.files.push(LetterFile::OnDisk("/plan.pdf".into()));
        assert!(!letter.is_blank());
    }
}
