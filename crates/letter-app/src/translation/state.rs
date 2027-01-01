//! What is translated at the moment. It lives in memory only: nothing of a
//! translation reaches the database, the search or a log.

use std::collections::{HashMap, HashSet};

use futures::{channel::oneshot, future::Shared};
use gpui::Task;
use letter_mail::MessageId;
use letter_translate::{LanguagePair, ModelError, Paragraph, Translated};
use tokio::task::JoinHandle;

/// Letters of one mail that are translated without another word.
pub const PORTION: usize = 60_000;
/// Paragraphs that are kept. Beyond it all are forgotten and those on the
/// screen are translated again.
const MOST_PARAGRAPHS: usize = 20_000;

/// `Session::area::<Translations>`.
#[derive(Default)]
pub struct Translations {
    pub mails: HashMap<MessageId, MailTranslation>,
    /// The language of mail that was looked at; `None` when nobody can tell.
    pub languages: HashMap<MessageId, Option<String>>,
    /// While the languages of mail that was opened are looked for.
    pub hearing: Option<Shared<oneshot::Receiver<()>>>,
    pub download: Option<Download>,
    words: HashMap<LanguagePair, HashMap<Paragraph, Translated>>,
    /// Grows whenever a view may have to show something else.
    pub revision: u64,
}

/// One mail that somebody wanted to read in another language.
pub struct MailTranslation {
    pub from: Option<String>,
    pub to: String,
    pub is_shown: bool,
    pub phase: Phase,
    /// The user is choosing another language.
    pub choice: Option<Choice>,
    /// Letters that may be translated before the user is asked again.
    pub limit: usize,
    pub asked: HashSet<Paragraph>,
    pub letters: usize,
    /// The length of a paragraph that is beyond `limit`.
    pub rest: Option<usize>,
    pub waiting: Vec<Paragraph>,
    pub work: Option<Work>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    From,
    To,
}

pub enum Phase {
    /// Its language is being found out.
    Listening,
    /// Nobody can tell the language, so the user is asked.
    Unknown,
    /// Nothing leads from one language to the other.
    NoWay,
    /// So many bytes are missing.
    Missing(u64),
    /// The words are here, or come one by one.
    Open,
    Failed,
}

/// Dropping it stops the helper program.
pub struct Work {
    pub worker: JoinHandle<()>,
    pub _listening: Task<()>,
}

impl Drop for Work {
    fn drop(&mut self) {
        self.worker.abort();
    }
}

/// Languages on their way to this computer, for one mail.
pub struct Download {
    pub message: MessageId,
    pub received: u64,
    pub total: u64,
    pub _work: Work,
}

/// Why there is no language, for the line above the mail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadFault {
    Offline,
    Disk,
    Refused,
}

impl From<&ModelError> for DownloadFault {
    fn from(error: &ModelError) -> Self {
        match error {
            ModelError::Unreachable(_) | ModelError::Broken(_) => Self::Offline,
            ModelError::Disk { .. } => Self::Disk,
            ModelError::Status(_) | ModelError::Changed { .. } => Self::Refused,
        }
    }
}

impl MailTranslation {
    pub fn new(from: Option<String>, to: String) -> Self {
        Self {
            from,
            to,
            is_shown: true,
            phase: Phase::Listening,
            choice: None,
            limit: PORTION,
            asked: HashSet::new(),
            letters: 0,
            rest: None,
            waiting: Vec::new(),
            work: None,
        }
    }

    pub fn pair(&self) -> Option<LanguagePair> {
        Some(LanguagePair::new(self.from.clone()?, &self.to))
    }

    /// Asks for everything again, after a fault or in another language.
    pub fn start_over(&mut self) {
        self.work = None;
        self.asked.clear();
        self.waiting.clear();
        self.letters = 0;
        self.rest = None;
    }

    /// Allows one more portion, and a paragraph that is longer than that.
    pub fn allow_rest(&mut self) {
        let next = self.rest.take().unwrap_or_default();
        self.limit += PORTION.max(next);
    }

    /// Takes a paragraph unless it was asked for or is beyond the limit.
    pub fn ask(&mut self, paragraph: Paragraph) {
        if self.asked.contains(&paragraph) {
            return;
        }
        let length = paragraph.text.len();
        if self.letters + length > self.limit {
            self.rest.get_or_insert(length);
            return;
        }
        self.letters += length;
        self.asked.insert(paragraph.clone());
        self.waiting.push(paragraph);
    }
}

impl Translations {
    /// The mail, when its words are to be shown in another language now.
    pub fn shown(&self, message: MessageId) -> Option<&MailTranslation> {
        let mail = self.mails.get(&message)?;
        (mail.is_shown && matches!(mail.phase, Phase::Open)).then_some(mail)
    }

    /// A paragraph of a mail that is shown translated, once it is there.
    pub fn words(&self, message: MessageId, paragraph: &Paragraph) -> Option<&Translated> {
        let pair = self.shown(message)?.pair()?;
        self.words.get(&pair)?.get(paragraph)
    }

    pub fn has_words(&self, pair: &LanguagePair, paragraph: &Paragraph) -> bool {
        let known = self.words.get(pair);
        known.is_some_and(|known| known.contains_key(paragraph))
    }

    /// Whether the first words are here.
    pub fn has_begun(&self, message: MessageId) -> bool {
        self.shown(message).is_some_and(|mail| {
            let mut asked = mail.asked.iter();
            asked.any(|paragraph| self.words(message, paragraph).is_some())
        })
    }

    /// How many of the paragraphs that were asked for are here. One alone has
    /// no progress.
    pub fn progress(&self, message: MessageId) -> Option<(usize, usize)> {
        let mail = self.shown(message)?;
        let done = mail.asked.iter();
        let done = done.filter(|paragraph| self.words(message, paragraph).is_some());
        (mail.asked.len() > 1).then(|| (done.count(), mail.asked.len()))
    }

    /// Sentences of a mail that were left as written.
    pub fn kept(&self, message: MessageId) -> usize {
        let Some(mail) = self.shown(message) else {
            return 0;
        };
        let words = mail.asked.iter();
        let words = words.filter_map(|paragraph| self.words(message, paragraph));
        words.map(|words| words.kept).sum()
    }

    pub fn keep(&mut self, pair: &LanguagePair, paragraph: Paragraph, words: Translated) {
        let count: usize = self.words.values().map(HashMap::len).sum();
        if count >= MOST_PARAGRAPHS {
            self.words.clear();
            for mail in self.mails.values_mut() {
                mail.asked.clear();
                mail.letters = 0;
            }
        }
        self.words
            .entry(pair.clone())
            .or_default()
            .insert(paragraph, words);
        self.revision += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_mail_counts_its_paragraphs_and_a_short_one_does_not() {
        let mut all = Translations::default();
        let id = MessageId(1);
        let paragraph = |text: &str| Paragraph {
            text: text.into(),
            links: Vec::new(),
        };
        let words = |index| Translated {
            index,
            text: String::new(),
            links: Vec::new(),
            kept: 0,
        };
        let mut mail = MailTranslation::new(Some("cs".into()), "ru".into());
        mail.phase = Phase::Open;
        mail.ask(paragraph("one"));
        let pair = mail.pair().expect("both languages");
        all.mails.insert(id, mail);
        assert_eq!(all.progress(id), None);

        let mail = all.mails.get_mut(&id).expect("the mail");
        mail.ask(paragraph("two"));
        mail.ask(paragraph("three"));
        for (done, text) in ["one", "two", "three"].into_iter().enumerate() {
            assert_eq!(all.progress(id), Some((done, 3)));
            all.keep(&pair, paragraph(text), words(done));
        }
        assert_eq!(all.progress(id), Some((3, 3)));
    }

    #[test]
    fn a_long_mail_stops_at_its_portion_and_goes_on_when_asked() {
        let mut mail = MailTranslation::new(Some("cs".into()), "ru".into());
        let paragraph = |sign: &str| Paragraph {
            text: sign.repeat(PORTION / 2),
            links: Vec::new(),
        };
        for sign in ["a", "a", "b", "c"] {
            mail.ask(paragraph(sign));
        }
        assert_eq!(mail.waiting.len(), 2);
        assert!(mail.rest.is_some());
        mail.allow_rest();
        mail.ask(paragraph("c"));
        assert_eq!(mail.waiting.len(), 3);

        let mut mail = MailTranslation::new(Some("cs".into()), "ru".into());
        let endless = Paragraph {
            text: "a".repeat(PORTION * 4),
            links: Vec::new(),
        };
        mail.ask(endless.clone());
        assert!(mail.waiting.is_empty(), "nobody has agreed to it yet");
        mail.allow_rest();
        mail.ask(endless);
        assert_eq!(mail.waiting.len(), 1);
    }
}
