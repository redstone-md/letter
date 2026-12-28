//! Receipts and out-of-office answers.

use letter_core::{MessageContent, TextPart};

use super::demand::{Lexicon, Rest, Text, Topic};
use crate::model::finding::{AutomaticAnswer, Finding, What};

/// A receipt without any mark in its headers is short; a longer text may
/// already hold the answer.
const LONGEST_RECEIPT: usize = 1_200;
/// Words in sentences that belong to no receipt. Beyond this, somebody or some
/// program answered, whatever the first sentence says.
const MOST_OTHER_WORDS: usize = 10;
/// What a receipt says beside "we have received your request".
const OF_A_RECEIPT: [Topic; 5] = [
    Topic::ReceiptPromise,
    Topic::Promise,
    Topic::Advice,
    Topic::ServiceQuestion,
    Topic::AnswerPanel,
];

/// The signs that a machine sent a mail in answer to something.
///
/// The headers decide. Without them the words must be plain: taking a real
/// answer for a receipt would hide it, the reverse only shows one mail more.
pub struct Machine<'a> {
    pub content: &'a MessageContent,
    pub lexicon: &'a Lexicon,
    /// `None` when it only repeats an older one: "Re: Automatic reply" was
    /// written by a person.
    pub subject: Option<&'a Text>,
    pub body: Vec<&'a Text>,
}

impl Machine<'_> {
    /// A loss, a question or a demand speaks against a receipt without marks.
    pub fn answer(&self, findings: &[Finding]) -> Option<AutomaticAnswer> {
        // The subject of a reply repeats the words of the mail it answers.
        let is_said_now =
            |found: &Finding| self.subject.is_some() || found.source.part != TextPart::Subject;
        let says = |is_sign: fn(&What) -> bool| {
            findings
                .iter()
                .any(|found| found.counts && is_said_now(found) && is_sign(&found.what))
        };
        let has_loss = says(|what| matches!(what, What::Loss(_)));
        let is_certain = self.is_certain();
        let is_marked = self.is_marked() || is_certain;
        let is_absence =
            self.subject_says(Topic::Absence) || (is_certain && self.body_says(Topic::Absence));
        if is_absence && !has_loss && (is_certain || !says(|what| *what == What::Question)) {
            return Some(AutomaticAnswer::Absence);
        }
        let confirms = self.subject_says(Topic::Receipt) || self.body_says(Topic::Receipt);
        let asks = says(|what| {
            matches!(
                what,
                What::Question | What::Request | What::Demand | What::Deadline(_)
            )
        });
        // Help desks send whole answers with the mark of a machine: "we received
        // your request and looked at it. Which disk may we replace?"
        let is_pure = confirms && !has_loss && !asks && self.is_short();
        let promises =
            self.subject_says(Topic::ReceiptPromise) || self.body_says(Topic::ReceiptPromise);
        if is_pure && (promises || is_marked) && self.says_little_else() {
            return Some(AutomaticAnswer::Receipt);
        }
        is_marked.then_some(AutomaticAnswer::Other)
    }

    /// The mail says itself that it is an answer without a writer.
    ///
    /// "auto-generated" is not enough: tickets and reminders are marked so.
    pub fn is_certain(&self) -> bool {
        self.submitted().starts_with("auto-replied")
            || self.content.precedence.as_deref().map(str::trim) == Some("auto_reply")
            || self.subject_says(Topic::AutomaticReply)
            || self.is_titled_absence()
            || self.body_says(Topic::AutomaticNote)
    }

    /// "Out of office: Offer". A person's "On holiday, please sign" has no
    /// colon behind it.
    fn is_titled_absence(&self) -> bool {
        self.subject.is_some_and(|subject| {
            let found = self.lexicon.find(Topic::Absence, subject);
            found
                .first()
                .is_some_and(|words| words.first == 0 && subject.word(words.last + 1) == Some(":"))
        })
    }

    fn is_marked(&self) -> bool {
        !self.submitted().is_empty() && !self.submitted().starts_with("no")
    }

    fn submitted(&self) -> &str {
        self.content
            .auto_submitted
            .as_deref()
            .unwrap_or_default()
            .trim()
    }

    fn subject_says(&self, topic: Topic) -> bool {
        self.subject
            .is_some_and(|subject| self.lexicon.has(topic, subject))
    }

    fn body_says(&self, topic: Topic) -> bool {
        self.body.iter().any(|text| self.lexicon.has(topic, text))
    }

    fn says_little_else(&self) -> bool {
        self.body.iter().all(|text| {
            let rest = Rest::of(self.lexicon, text).without(&OF_A_RECEIPT);
            rest.in_other_sentences() <= MOST_OTHER_WORDS
        })
    }

    fn is_short(&self) -> bool {
        self.content
            .alternatives
            .iter()
            .all(|text| super::demand::own_length(text) < LONGEST_RECEIPT)
    }
}
