//! Whether two encoded messages say the same.

use crate::domain::outgoing::OutgoingMail;

const BOUNDARY: &str = "boundary=\"";
/// Every encoding makes them anew.
const MADE_ANEW: [&str; 2] = ["message-id:", "date:"];

/// Compares everything but the id, the date and the marks between the parts.
/// In doubt the answer is no.
pub(crate) fn says_the_same(one: &OutgoingMail, other: &OutgoingMail) -> bool {
    one.sender == other.sender
        && one.recipients == other.recipients
        && one.blind_copies == other.blind_copies
        && essence(&one.raw) == essence(&other.raw)
}

fn essence(raw: &[u8]) -> String {
    let raw = String::from_utf8_lossy(raw);
    let (head, body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
    let mut text = String::with_capacity(raw.len());
    let mut is_kept = true;
    for line in head.split("\r\n") {
        // A folded line belongs to the header above it.
        if !line.starts_with([' ', '\t']) {
            let line = line.to_ascii_lowercase();
            is_kept = !MADE_ANEW.iter().any(|name| line.starts_with(name));
        }
        if is_kept {
            text.push_str(line);
            text.push('\n');
        }
    }
    text.push('\n');
    text.push_str(body);
    let mut marks: Vec<String> = Vec::new();
    for (at, _) in text.match_indices(BOUNDARY) {
        let mark = text[at + BOUNDARY.len()..].split('"').next();
        let mark = mark.filter(|mark| !mark.is_empty() && !marks.iter().any(|it| it == mark));
        marks.extend(mark.map(str::to_owned));
    }
    for (index, mark) in marks.iter().enumerate() {
        text = text.replace(mark.as_str(), &format!("part {index}"));
    }
    text
}

#[cfg(test)]
mod tests {
    use letter_accounts::{Account, Endpoint, Security};
    use letter_core::Address;

    use super::*;
    use crate::{
        domain::draft::Draft, domain::message::AttachedFile,
        infrastructure::composing::MimeComposer,
    };

    #[test]
    fn the_same_letter_is_known_and_another_word_too() {
        let endpoint = || Endpoint::new("127.0.0.1", 1, Security::Plain, "me@example.com");
        let account = Account::new("Me", "me@example.com", endpoint(), endpoint());
        let account = account.expect("an account");
        let encode = |draft: &Draft| MimeComposer.prepare(&account, draft).expect("encoded");
        let offer = Draft {
            to: Address::parse_list("ann@example.org"),
            subject: "Offer".into(),
            body: "Four hundred".into(),
            files: vec![AttachedFile {
                name: "offer.pdf".into(),
                data: vec![7; 300],
            }],
            ..Draft::default()
        };
        let sent = encode(&offer);
        assert_ne!(sent.rfc_id, encode(&offer).rfc_id);
        assert!(says_the_same(&sent, &encode(&offer)));

        let changes: [fn(&mut Draft); 4] = [
            |draft| draft.body = "Five hundred".into(),
            |draft| draft.subject = "Our offer".into(),
            |draft| draft.bcc = Address::parse_list("eva@example.org"),
            |draft| draft.files[0].data[0] = 8,
        ];
        for change in changes {
            let mut other = offer.clone();
            change(&mut other);
            assert!(!says_the_same(&sent, &encode(&other)));
        }
    }
}
