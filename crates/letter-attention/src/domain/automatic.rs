//! Receipts and out-of-office answers.

use letter_core::MessageContent;

use super::demand::{Lexicon, Text, Topic};
use crate::model::finding::AutomaticAnswer;

/// A receipt without any mark in its headers is short; a longer text may
/// already hold the answer.
const LONGEST_RECEIPT: usize = 1_200;

/// Says whether a machine sent this in answer to something.
///
/// The headers decide. Without them the words must be plain: taking a real
/// answer for a receipt would hide it, the reverse only shows one mail more.
/// `has_loss` therefore speaks against a receipt.
pub fn automatic_answer(
    content: &MessageContent,
    lexicon: &Lexicon,
    subject: &Text,
    body: &[&Text],
    has_loss: bool,
) -> Option<AutomaticAnswer> {
    let says =
        |topic| lexicon.has(topic, subject) || body.iter().any(|text| lexicon.has(topic, text));
    let is_marked = is_marked(content);
    let names_itself = says(Topic::AutomaticReply);
    let is_absence = lexicon.has(Topic::Absence, subject)
        || ((is_marked || names_itself) && says(Topic::Absence));
    if is_absence && !has_loss {
        return Some(AutomaticAnswer::Absence);
    }
    let confirms = says(Topic::Receipt);
    if confirms && (is_marked || names_itself) {
        return Some(AutomaticAnswer::Receipt);
    }
    let length = content
        .alternatives
        .iter()
        .map(super::demand::own_length)
        .max()
        .unwrap_or_default();
    let is_plain_receipt = confirms && says(Topic::ReceiptPromise) && length < LONGEST_RECEIPT;
    if is_plain_receipt && !has_loss {
        return Some(AutomaticAnswer::Receipt);
    }
    (is_marked || names_itself).then_some(AutomaticAnswer::Other)
}

fn is_marked(content: &MessageContent) -> bool {
    let submitted = content.auto_submitted.as_deref().map(str::trim);
    submitted.is_some_and(|value| !value.is_empty() && !value.starts_with("no"))
        || content.precedence.as_deref().map(str::trim) == Some("auto_reply")
}
