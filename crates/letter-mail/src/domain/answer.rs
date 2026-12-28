//! How a new message begins that answers or forwards another one.

use std::collections::HashSet;

use letter_accounts::Account;
use letter_core::{Address, MessageContent};

use super::{
    draft::{Draft, Original},
    message::Message,
};

/// The first one and the nearest ones name the thread; longer lists are
/// refused by some servers.
const MAX_REFERENCES: usize = 30;

/// Who gets an answer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum AnswerTo {
    /// The sender, or whom the sender names in `Reply-To`.
    #[default]
    One,
    /// Everybody who got the message as well.
    All,
}

impl Draft {
    /// An answer without text yet. It goes out from the address that the
    /// message was written to. `from` is `None` when it was written to none of
    /// the user's, and the main address will send.
    pub fn answer(
        message: &Message,
        content: &MessageContent,
        account: &Account,
        to: AnswerTo,
    ) -> Self {
        let (to, cc) = recipients(message, content, account, to);
        Self {
            from: written_to(message, content, account),
            to,
            cc,
            subject: answer_subject(&message.subject),
            in_reply_to: Some(message.rfc_id.clone()),
            references: ancestry(message),
            ..Self::default()
        }
    }

    /// Passes a message on, without text and recipients yet. The attachments of
    /// a message that is forwarded in the text go into `files`.
    ///
    /// It belongs to the thread, but it does not say that it is an answer.
    pub fn forward(
        message: &Message,
        content: &MessageContent,
        account: &Account,
        original: Original,
    ) -> Self {
        Self {
            from: written_to(message, content, account),
            subject: prefixed("Fwd", &["fwd:", "fw:"], &message.subject),
            references: ancestry(message),
            original: Some(original),
            ..Self::default()
        }
    }
}

pub(super) fn answer_subject(subject: &str) -> String {
    prefixed("Re", &["re:"], subject)
}

fn prefixed(prefix: &str, known: &[&str], subject: &str) -> String {
    let lower = subject.trim_start().to_lowercase();
    if known.iter().any(|known| lower.starts_with(known)) {
        subject.to_owned()
    } else {
        format!("{prefix}: {subject}")
    }
}

/// The ids for `References`: the message and those before it.
pub(super) fn ancestry(message: &Message) -> Vec<String> {
    let mut references = message.references.clone();
    references.push(message.rfc_id.clone());
    if references.len() > MAX_REFERENCES {
        references.drain(1..=references.len() - MAX_REFERENCES);
    }
    references
}

/// The people in To and in Cc, none of them twice and none the user.
fn recipients(
    message: &Message,
    content: &MessageContent,
    account: &Account,
    answer: AnswerTo,
) -> (Vec<Address>, Vec<Address>) {
    let is_other = |address: &&Address| !account.is_own(&address.email);
    let mut everyone = People::default();
    if message.outgoing {
        // The user goes on writing to the same people.
        let (to, cc) = match answer {
            AnswerTo::One => {
                let first = content.recipients().filter(is_other).take(1);
                (everyone.add(first), Vec::new())
            }
            AnswerTo::All => (
                everyone.add(content.to.iter().filter(is_other)),
                everyone.add(content.cc.iter().filter(is_other)),
            ),
        };
        if !to.is_empty() || !cc.is_empty() {
            return (to, cc);
        }
    }
    // Forms on a website send in the name of the user and name the visitor in
    // Reply-To; some shops name the user there.
    let senders = [&content.reply_to, &content.from]
        .into_iter()
        .find(|list| list.iter().any(|address| is_other(&address)));
    let mut to = everyone.add(senders.into_iter().flatten().filter(is_other));
    let mut cc = Vec::new();
    if answer == AnswerTo::All {
        to.extend(everyone.add(content.to.iter().filter(is_other)));
        cc = everyone.add(content.cc.iter().filter(is_other));
    }
    if to.is_empty() && cc.is_empty() {
        // A note to self.
        let own = content.reply_to.iter().chain(&content.from);
        to = everyone.add(own.take(1));
    }
    (to, cc)
}

#[derive(Default)]
struct People {
    known: HashSet<String>,
}

impl People {
    /// Those who were not there before.
    fn add<'a>(&mut self, people: impl Iterator<Item = &'a Address>) -> Vec<Address> {
        people
            .filter(|person| self.known.insert(person.email.to_lowercase()))
            .cloned()
            .collect()
    }
}

/// The address of the user in this conversation, with the name it goes by.
fn written_to(message: &Message, content: &MessageContent, account: &Account) -> Option<Address> {
    let sender = message.outgoing.then_some(message.from.email.as_str());
    let named = content.recipients().map(|address| address.email.as_str());
    // A blind copy or a list is known only by the way it came.
    let delivered = content.delivered_to.iter().map(String::as_str);
    let identity = sender
        .into_iter()
        .chain(named)
        .chain(delivered)
        .find_map(|email| account.identity_of(email))?;
    Some(Address::new(identity.name, identity.email))
}
