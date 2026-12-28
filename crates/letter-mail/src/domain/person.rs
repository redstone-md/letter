use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_core::{Address, MessageContent};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PersonId(pub i64);

/// An entry of the address book, which is built from mail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub id: PersonId,
    /// The one the user gave, else the one from mail, else the address.
    pub name: String,
    /// The one used last first.
    pub addresses: Vec<PersonAddress>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonAddress {
    pub email: String,
    /// When mail came from it.
    pub heard_at: Option<DateTime<Utc>>,
    /// When the user wrote to it, for each account.
    pub written_at: Vec<(AccountId, DateTime<Utc>)>,
}

/// A line of the completion under a recipient field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    pub person: PersonId,
    pub address: Address,
    /// When the user last wrote to it from the account of the draft.
    pub written_at: Option<DateTime<Utc>>,
}

/// A message as the address book sees it.
#[derive(Debug, Clone, Copy)]
pub struct Correspondence<'a> {
    pub account: &'a AccountId,
    pub content: &'a MessageContent,
    /// The user wrote it.
    pub is_outgoing: bool,
    pub at: DateTime<Utc>,
}

impl<'a> Correspondence<'a> {
    /// A letter to more people than this is a circular, and the work for one
    /// message has to end.
    const MOST_RECIPIENTS: usize = 100;

    /// Whom the address book learns from this message: the people the user
    /// wrote to, or the person who wrote. Empty for mail that no person wrote.
    pub fn others(&self) -> Vec<&'a Address> {
        let content = self.content;
        if is_by_machine(content) {
            return Vec::new();
        }
        let others: Vec<_> = if self.is_outgoing {
            content.recipients().take(Self::MOST_RECIPIENTS).collect()
        } else {
            match content.from.as_slice() {
                // A monitor or a forger that uses the address of the user.
                [sender] if sender.is(self.account.as_str()) => Vec::new(),
                [sender] if !content.flagged_as_spam => vec![sender],
                // Several senders contradict each other.
                _ => Vec::new(),
            }
        };
        others
            .into_iter()
            .filter(|address| takes_answers(&address.email))
            .collect()
    }
}

fn is_by_machine(content: &MessageContent) -> bool {
    let is_submitted_by_machine = content
        .auto_submitted
        .as_deref()
        .is_some_and(|mark| !mark.trim().starts_with("no"));
    let is_automatic_reply = content.precedence.as_deref().map(str::trim) == Some("auto_reply");
    content.is_bulk() || is_submitted_by_machine || is_automatic_reply || content.failure.is_some()
}

/// Marks that nobody sees, some of which turn the text around them.
pub fn is_invisible(c: char) -> bool {
    matches!(c,
        '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{e0000}'..='\u{e007f}')
}

/// Whether somebody may read what is sent there.
fn takes_answers(email: &str) -> bool {
    /// The longest address that mail can carry (RFC 5321).
    const LONGEST: usize = 254;
    const ROBOTS: [&str; 11] = [
        "noreply",
        "donotreply",
        "dontreply",
        "nereply",
        "neodpovidat",
        "mailerdaemon",
        "bounce",
        "notification",
        "newsletter",
        "unsubscribe",
        "autoreply",
    ];
    let Some((name, domain)) = email.rsplit_once('@') else {
        return false;
    };
    let is_broken = name.is_empty()
        || domain.is_empty()
        || email.len() > LONGEST
        // Taken over into a recipient field, these would read as several
        // addresses or look like another one.
        || email.contains(|c: char| c.is_whitespace() || c.is_control() || is_invisible(c))
        || email.contains([',', ';', '<', '>', '"']);
    if is_broken {
        return false;
    }
    let name = name.to_lowercase();
    // `reply+token@` answers one thread of a service and is useless later.
    if name.starts_with("reply+") || name.contains("noreply") {
        return false;
    }
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).collect();
    // From each word on, so that `shop-no-reply` counts and `arno.reply` does not.
    !(0..words.len()).any(|first| {
        let rest = words[first..].concat();
        ROBOTS.iter().any(|robot| rest.starts_with(robot))
    })
}
