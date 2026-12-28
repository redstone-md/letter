//! Reports that a message did not arrive (RFC 3464).

use letter_core::DeliveryFailure;
use mail_parser::{MessageParser, MessageRef};

use super::{
    files::media_type,
    headers::{ids, text},
    tidy::one_line,
};

/// Enough for a report about many recipients.
const MAX_REPORT: usize = 64 * 1024;
const MAX_EXPLANATION: usize = 1000;

/// `None` unless a recipient was refused for good. A delay is no failure.
pub(super) fn failure_of(message: MessageRef<'_>) -> Option<DeliveryFailure> {
    let report = message.parts().find(|part| {
        matches!(
            media_type(part).as_str(),
            "message/delivery-status" | "message/global-delivery-status"
        )
    });
    let Some(report) = report else {
        // Exim wrote no report for a long time, only this header.
        let recipient = text(message.headers(), "X-Failed-Recipients")?;
        return Some(DeliveryFailure {
            message_id: returned_id(message),
            recipient: recipient.split(',').next().map(mailbox),
            ..DeliveryFailure::default()
        });
    };
    let report = report.decoded();
    let report = String::from_utf8_lossy(&report[..report.len().min(MAX_REPORT)]);
    let blocks = Block::read_all(&report);
    let refused = blocks.iter().find(|block| block.is_refusal())?;
    let explanation = refused.value("diagnostic-code").unwrap_or_default();
    let explanation = without_kind(&explanation).to_owned();
    Some(DeliveryFailure {
        message_id: blocks
            .iter()
            .find_map(|block| block.value("x-original-message-id"))
            .map(|id| id.trim_matches(['<', '>']).to_owned())
            .or_else(|| returned_id(message)),
        recipient: refused
            .value("final-recipient")
            .or_else(|| refused.value("original-recipient"))
            .map(|recipient| mailbox(without_kind(&recipient))),
        status: refused.status(),
        explanation: explanation.chars().take(MAX_EXPLANATION).collect(),
    })
}

/// The fields about one recipient, or about the report itself.
struct Block(Vec<(String, String)>);

impl Block {
    fn read_all(report: &str) -> Vec<Self> {
        let mut blocks = vec![Self(Vec::new())];
        for line in report.lines() {
            let Some(Self(fields)) = blocks.last_mut() else {
                break;
            };
            if line.trim().is_empty() {
                if !fields.is_empty() {
                    blocks.push(Self(Vec::new()));
                }
            } else if line.starts_with([' ', '\t']) {
                if let Some((_, value)) = fields.last_mut() {
                    value.push(' ');
                    value.push_str(line.trim());
                }
            } else if let Some((name, value)) = line.split_once(':') {
                fields.push((name.trim().to_lowercase(), value.trim().to_owned()));
            }
        }
        blocks
    }

    fn value(&self, name: &str) -> Option<String> {
        let (_, value) = self.0.iter().find(|(given, _)| given == name)?;
        Some(one_line(value))
    }

    /// `5.1.1` without the comment that may follow it.
    fn status(&self) -> String {
        let status = self.value("status").unwrap_or_default();
        status
            .split([' ', '('])
            .next()
            .unwrap_or_default()
            .to_owned()
    }

    fn is_refusal(&self) -> bool {
        match self.value("action") {
            // A comment may follow, as after the status.
            Some(action) => action
                .split([' ', '(', ';'])
                .next()
                .is_some_and(|action| action.eq_ignore_ascii_case("failed")),
            None => self.status().starts_with('5'),
        }
    }
}

/// `rfc822; ann@example.com` and `smtp; 550 no such user`.
fn without_kind(value: &str) -> &str {
    value.split_once(';').map_or(value, |(_, rest)| rest.trim())
}

fn mailbox(address: &str) -> String {
    address.trim().trim_matches(['<', '>']).to_lowercase()
}

/// The report brings the message back, or at least its headers.
fn returned_id(message: MessageRef<'_>) -> Option<String> {
    message
        .parts()
        .find_map(|part| {
            if let Some(returned) = part.nested() {
                return returned.headers().message_id().map(str::to_owned);
            }
            if media_type(&part) != "text/rfc822-headers" {
                return None;
            }
            let block = part.decoded();
            let returned = MessageParser::new().parse_headers(&block)?;
            returned.message_id().map(str::to_owned)
        })
        .or_else(|| ids(message.headers().in_reply_to()).next())
}
