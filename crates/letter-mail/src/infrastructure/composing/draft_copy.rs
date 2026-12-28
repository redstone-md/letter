//! A draft as a message for the Drafts folder, readable by other programs.

use letter_accounts::Account;
use letter_core::{Address, MessageKey};
use lettre::message::{
    Mailbox, Message,
    header::{Bcc, Cc, To},
};

use super::MimeComposer;
use crate::domain::{
    draft::{Draft, Original},
    error::MailError,
    stored_draft::for_server,
};

/// The encoder wants a recipient, which a draft may not have yet. It never
/// reaches the server.
const NOBODY: &str = "nobody@letter.invalid";

/// Headers that somebody writes in a draft, and the moment it was saved.
/// Servers add others.
const WRITTEN_HEADERS: &[&str] = &["date", "from", "to", "cc", "bcc", "subject"];

/// One upload of a draft.
pub(crate) struct DraftVersion {
    pub rfc_id: String,
    pub digest: String,
    pub raw: Vec<u8>,
}

impl DraftVersion {
    /// Encodes what is there, however unfinished. Addresses that are none yet
    /// are left out, and so is what is too large. Blind copies are named: they
    /// would be lost for whoever goes on writing on another device.
    pub fn of(account: &Account, draft: Draft) -> Result<Self, MailError> {
        let mut draft = for_server(draft);
        let [to, cc, bcc] = [&mut draft.to, &mut draft.cc, &mut draft.bcc].map(mailboxes);
        draft.to = vec![Address::new("", NOBODY)];
        draft.cc = Vec::new();
        draft.bcc = Vec::new();
        let mut message = match MimeComposer::encode(account, &draft) {
            Ok(message) => message,
            Err(error) => {
                tracing::debug!(%error, "a draft is uploaded as plain text");
                MimeComposer::encode(account, &plain(draft))?
            }
        };
        set_people(&mut message, to, cc, bcc);
        let rfc_id = message
            .headers()
            .get_raw("Message-ID")
            .map(|id| id.trim_matches(['<', '>', ' ']).to_owned())
            .ok_or_else(|| MailError::InvalidDraft("it has no Message-ID".into()))?;
        let raw = message.formatted();
        Ok(Self {
            rfc_id,
            digest: version_digest(&raw),
            raw,
        })
    }
}

fn mailboxes(people: &mut Vec<Address>) -> Vec<Mailbox> {
    let people = std::mem::take(people);
    people
        .iter()
        .filter_map(|person| MimeComposer::mailbox(person).ok())
        .collect()
}

fn set_people(message: &mut Message, to: Vec<Mailbox>, cc: Vec<Mailbox>, bcc: Vec<Mailbox>) {
    let headers = message.headers_mut();
    headers.remove::<To>();
    if !to.is_empty() {
        headers.set(To::from(
            to.into_iter().collect::<lettre::message::Mailboxes>(),
        ));
    }
    if !cc.is_empty() {
        headers.set(Cc::from(
            cc.into_iter().collect::<lettre::message::Mailboxes>(),
        ));
    }
    if !bcc.is_empty() {
        headers.set(Bcc::from(
            bcc.into_iter().collect::<lettre::message::Mailboxes>(),
        ));
    }
}

/// The words alone, for a draft that cannot be encoded as it is: its sender may
/// be an address that was removed, or a reference may be unusable.
fn plain(mut draft: Draft) -> Draft {
    draft.from = None;
    draft.html = None;
    draft.in_reply_to = None;
    draft.references = Vec::new();
    match draft.original.take() {
        Some(Original::Quoted(original) | Original::Forwarded(original)) => {
            draft.body = [&draft.body, &original.intro, &original.text]
                .map(|text| text.trim_end())
                .join("\n\n");
        }
        Some(Original::Attached(file)) => draft.files.push(file),
        None => {}
    }
    draft
}

/// Tells one version of a draft from another with the same Message-ID, whatever
/// the server did to line ends and to headers of its own.
pub(crate) fn version_digest(raw: &[u8]) -> String {
    let lines: Vec<&[u8]> = raw
        .split(|byte| *byte == b'\n')
        .map(|line| line.strip_suffix(b"\r").unwrap_or(line))
        .collect();
    let end = lines.iter().position(|line| line.is_empty());
    let (headers, body) = lines.split_at(end.unwrap_or(lines.len()));
    let mut written = Vec::with_capacity(raw.len());
    let mut is_written = false;
    for line in headers {
        // A folded line belongs to the header above it.
        if !line.starts_with(b" ") && !line.starts_with(b"\t") {
            let name = line.split(|byte| *byte == b':').next().unwrap_or_default();
            is_written = WRITTEN_HEADERS
                .iter()
                .any(|known| name.trim_ascii().eq_ignore_ascii_case(known.as_bytes()));
        }
        if is_written {
            written.extend(line.iter().filter(|byte| !byte.is_ascii_whitespace()));
        }
    }
    written.push(b'\n');
    written.extend_from_slice(body.join(&b'\n').trim_ascii());
    MessageKey::digest(&written)
}

#[cfg(test)]
mod tests {
    use letter_accounts::{Endpoint, Security};

    use super::*;
    use crate::domain::{draft::OriginalText, message::AttachedFile};

    #[test]
    fn an_unfinished_draft_travels_with_its_words_and_without_large_files() {
        let endpoint = || Endpoint::new("127.0.0.1", 1, Security::Plain, "me@example.com");
        let account =
            Account::new("Me", "me@example.com", endpoint(), endpoint()).expect("an account");
        let file = |name: &str, size| AttachedFile {
            name: name.into(),
            data: vec![0; size],
        };
        let draft = Draft {
            // An alias that was removed meanwhile, and an address half typed.
            from: Some(Address::new("", "old@example.org")),
            to: Address::parse_list("ann@"),
            bcc: Address::parse_list("hidden@example.net"),
            body: "Good afternoon".into(),
            original: Some(Original::Quoted(OriginalText {
                intro: "Ann wrote:".into(),
                text: "Is Monday fine?".into(),
                html: None,
            })),
            files: vec![file("scan.pdf", 2 * 1024 * 1024), file("note.txt", 10)],
            ..Draft::default()
        };

        let version = DraftVersion::of(&account, draft).expect("a version");

        assert!(version.raw.len() < 10_000);
        let raw = String::from_utf8(version.raw).expect("text");
        for word in [
            "Good afternoon",
            "Is Monday fine?",
            "note.txt",
            "Bcc: hidden@example.net",
        ] {
            assert!(raw.contains(word), "{word}: {raw}");
        }
        assert!(!raw.contains("scan.pdf") && !raw.contains(NOBODY) && !raw.contains("\nTo:"));
    }
}
