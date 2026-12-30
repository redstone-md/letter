//! Whether a program wrote a mail.

use letter_core::MessageContent;

use crate::domain::{
    automatic::Machine,
    demand::{lexicon::Lexicon, zones::Zone},
};

pub(super) fn machine<'a>(
    lexicon: &'a Lexicon,
    content: &'a MessageContent,
    zones: &'a [Zone<'a>],
) -> Machine<'a> {
    Machine {
        content,
        lexicon,
        subject: zones
            .iter()
            .find(|zone| zone.is_subject() && !lexicon.is_reply(&zone.text))
            .map(|zone| &zone.text),
        body: zones
            .iter()
            .filter(|zone| zone.is_new_text())
            .map(|zone| &zone.text)
            .collect(),
    }
}

/// Nobody typed this mail for one reader.
pub(super) fn is_by_machine(content: &MessageContent) -> bool {
    let sender = content.sender().email.to_lowercase();
    let name = sender.split('@').next().unwrap_or_default();
    let is_robot = [
        "noreply",
        "no-reply",
        "donotreply",
        "do-not-reply",
        "notification",
        "newsletter",
    ]
    .iter()
    .any(|robot| name.contains(robot));
    is_robot
        || content.is_bulk()
        || content
            .auto_submitted
            .as_deref()
            .is_some_and(|value| value != "no")
}
