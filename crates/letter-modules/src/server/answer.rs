//! The JSON that a program receives. Every part of it is bounded, because
//! senders choose how long their texts and names are.

use letter_mail::{Address, Message, MessageSummary};
use serde_json::{Value, json};

/// Characters of the text in one answer; the rest comes with the next ones.
const TEXT_PART: usize = 50_000;
/// Characters of a subject.
const LINE: usize = 500;
/// Characters of a name or an address. No real address is longer.
const NAME: usize = 320;
const RECIPIENTS: usize = 100;

pub(super) fn listing(messages: &[MessageSummary]) -> String {
    messages
        .iter()
        .map(|message| {
            json!({
                "id": message.id.0,
                "account": message.account.as_str(),
                "from": person(&message.from),
                "subject": clip(&message.subject, LINE),
                "date": message.sent_at.to_rfc3339(),
                "preview": message.preview,
                "unread": !message.state.seen,
            })
        })
        .collect::<Value>()
        .to_string()
}

/// The message with its text from the character `start` on.
pub(super) fn full(message: &Message, start: usize) -> String {
    let mut rest = message.body.chars().skip(start);
    let body: String = rest.by_ref().take(TEXT_PART).collect();
    let next_start = rest.next().map(|_| start.saturating_add(TEXT_PART));
    let recipients: Vec<Value> = message
        .recipients
        .iter()
        .take(RECIPIENTS)
        .map(person)
        .collect();
    json!({
        "id": message.id.0,
        "account": message.account.as_str(),
        "from": person(&message.from),
        "to": recipients,
        "recipient_count": message.recipients.len(),
        "subject": clip(&message.subject, LINE),
        "date": message.sent_at.to_rfc3339(),
        "body": body,
        "next_start": next_start,
    })
    .to_string()
}

fn person(address: &Address) -> Value {
    json!({ "name": clip(&address.name, NAME), "email": clip(&address.email, NAME) })
}

fn clip(text: &str, length: usize) -> String {
    text.chars().take(length).collect()
}
