//! A message from the Drafts folder, turned back into a draft.

use letter_accounts::Account;
use letter_core::{Address, Gap, Protection};

use super::{
    MimeParser,
    charset::text_of,
    headers::{blind_copies, has_unfinished_people},
};
use crate::domain::{draft::Draft, message::ReadStage};

/// A draft that another program saved.
pub(crate) struct FoundDraft {
    pub content: Draft,
    /// Nothing of the message is missing in `content`, so its copy on the server
    /// may be replaced.
    pub is_whole: bool,
}

impl Draft {
    /// The draft that a message was made of, as far as the message tells.
    /// `None` when it cannot be read.
    pub fn from_source(raw: &[u8]) -> Option<Self> {
        Some(FoundDraft::taken_apart(raw)?.content)
    }
}

impl FoundDraft {
    /// Another sender than an address of the account is left out.
    pub fn read(account: &Account, raw: &[u8]) -> Option<Self> {
        let mut found = Self::taken_apart(raw)?;
        let is_foreign = |from: &mut Address| account.identity_of(&from.email).is_none();
        if found.content.from.take_if(is_foreign).is_some() {
            found.is_whole = false;
        }
        Some(found)
    }

    fn taken_apart(raw: &[u8]) -> Option<Self> {
        let message = MimeParser.parse(raw, None, ReadStage::Complete)?;
        let files: Vec<_> = (0..message.content.attachments.len())
            .map_while(|index| MimeParser.attached_file(raw, index))
            .collect();
        let content = message.content;
        let from = content.from.first().cloned();
        let blind = blind_copies(raw);
        // Files that stand alone in a draft are here, whatever the rules for
        // received mail say about them.
        let is_whole = !blind.is_cut
            && !has_unfinished_people(raw)
            && files.len() == content.attachments.len()
            && content.gaps.iter().all(|gap| matches!(gap, Gap::File(_)))
            && content.protection == Protection::None
            && content.calendar.is_empty();
        Some(Self {
            content: Draft {
                from,
                to: content.to,
                cc: content.cc,
                bcc: blind.people,
                subject: content.subject,
                body: written_text(raw).unwrap_or(message.body),
                html: message.html,
                // It stands in the text already, if there is one.
                signature: Some(String::new()),
                original: None,
                in_reply_to: content.in_reply_to,
                references: content.references,
                files,
            },
            is_whole,
        })
    }
}

/// The plain text as it was typed. The tidied one for the rules has lost blank
/// lines, the space after a signature's dashes, and signs that some languages
/// need. `None` when there is only a page.
fn written_text(raw: &[u8]) -> Option<String> {
    let message = MimeParser::open(raw)?;
    let parts: Vec<_> = message
        .root()
        .text_body()
        .filter(|part| part.is_text())
        .collect();
    let is_plain = !parts.is_empty()
        && !parts
            .iter()
            .any(|part| part.is_content_type("text", "html"));
    is_plain.then(|| {
        let texts: Vec<String> = parts
            .iter()
            .map(|part| text_of(part).text.replace("\r\n", "\n"))
            .collect();
        texts.join("\n\n").trim_end_matches('\n').to_owned()
    })
}

#[cfg(test)]
mod tests {
    use letter_accounts::{Endpoint, Security};

    use super::*;

    fn read(headers: &str, body: &str) -> FoundDraft {
        let endpoint = || Endpoint::new("127.0.0.1", 1, Security::Plain, "me@example.com");
        let account =
            Account::new("Me", "me@example.com", endpoint(), endpoint()).expect("an account");
        let raw = format!("Subject: Offer\n{headers}\n{body}").replace('\n', "\r\n");
        FoundDraft::read(&account, raw.as_bytes()).expect("a draft")
    }

    #[test]
    fn the_text_stays_as_it_was_typed() {
        let typed = "Hello,\n\n\n\n    \u{200f}שלום\n-- \nMe";

        let found = read(
            "From: me@example.com\nMIME-Version: 1.0\n\
             Content-Type: text/plain; charset=utf-8\nContent-Transfer-Encoding: 8bit\n",
            &format!("{typed}\n"),
        );

        assert_eq!(found.content.body, typed);
        assert!(found.is_whole);
    }

    #[test]
    fn what_cannot_be_taken_over_keeps_the_version_on_the_server() {
        let crowd: Vec<String> = (0..2001).map(|n| format!("p{n}@example.net")).collect();
        for headers in [
            "From: alias@example.org\n".to_owned(),
            "To: Ann, bob@example.net\n".to_owned(),
            "Bcc: ann\n".to_owned(),
            format!("Bcc: {}\n", crowd.join(",\n ")),
        ] {
            assert!(!read(&headers, "Hello").is_whole, "{headers:.60}");
        }
        assert!(read("To: Ann <ann@example.net>\nBcc:\n", "Hello").is_whole);
    }
}
