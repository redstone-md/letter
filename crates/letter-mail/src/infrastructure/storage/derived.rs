//! What a stored row holds beside the words of the mail itself.

use chrono::Utc;
use letter_core::MessageKey;

use crate::domain::reply_text::ReplyText;

const PREVIEW_LENGTH: usize = 160;

/// A Message-ID as a number: 64 bits of a digest, which nobody can aim at
/// another message by accident.
pub(super) fn rfc_hash(rfc_id: &str) -> i64 {
    let digest = MessageKey::digest(rfc_id.trim().as_bytes());
    let digits = digest.get(..16).unwrap_or_default();
    u64::from_str_radix(digits, 16)
        .unwrap_or_default()
        .cast_signed()
}

pub(super) fn preview(body: &str) -> String {
    let fresh = ReplyText::split(body).fresh;
    let mut text = String::new();
    let mut length = 0;
    for word in fresh.split_whitespace() {
        length += word.chars().count() + 1;
        if length > PREVIEW_LENGTH + 1 {
            break;
        }
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(word);
    }
    text
}

/// The moment that `lost_at` and `used_at` count in.
pub(super) fn now() -> i64 {
    Utc::now().timestamp()
}
