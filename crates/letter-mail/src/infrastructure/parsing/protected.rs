//! Recognises encrypted and signed messages. Nothing is decrypted or checked.

use letter_core::{Alternative, Protection};
use mail_parser::{MessagePart, MessageRef};

use super::files::media_type;

pub(super) fn protection_of(message: MessageRef<'_>, texts: &[Alternative]) -> Protection {
    let by_parts = message.parts().map(|part| protection_by_type(&part));
    let by_text = texts.iter().map(|part| protection_by_text(&part.text));
    by_parts
        .chain(by_text)
        .max_by_key(|protection| match protection {
            Protection::None => 0,
            Protection::Signed => 1,
            Protection::Encrypted => 2,
        })
        .unwrap_or_default()
}

/// Whether the text of a signed message is wrapped in the signature, where
/// Letter cannot read it.
pub(super) fn is_wrapped(part: &MessagePart<'_>) -> bool {
    is_smime(part) && protection_by_type(part) == Protection::Signed
}

fn is_smime(part: &MessagePart<'_>) -> bool {
    matches!(
        media_type(part).as_str(),
        "application/pkcs7-mime" | "application/x-pkcs7-mime"
    )
}

fn protection_by_type(part: &MessagePart<'_>) -> Protection {
    if is_smime(part) {
        let kind = part
            .content_type()
            .and_then(|kind| kind.attribute("smime-type"))
            .unwrap_or_default()
            .to_lowercase();
        return match kind.as_str() {
            "signed-data" => Protection::Signed,
            // Certificates and compressed data protect nothing.
            "certs-only" | "compressed-data" => Protection::None,
            _ => Protection::Encrypted,
        };
    }
    match media_type(part).as_str() {
        // The last one is mail protected by Microsoft 365.
        "multipart/encrypted"
        | "application/pgp-encrypted"
        | "application/x-microsoft-rpmsg-message" => Protection::Encrypted,
        "multipart/signed" => Protection::Signed,
        _ => Protection::None,
    }
}

/// PGP inside the text. A quoted block belongs to an earlier message.
fn protection_by_text(text: &str) -> Protection {
    let has = |title: &str| text.contains(title) && text.lines().any(|line| line.trim() == title);
    if has("-----BEGIN PGP MESSAGE-----") {
        Protection::Encrypted
    } else if has("-----BEGIN PGP SIGNED MESSAGE-----") {
        Protection::Signed
    } else {
        Protection::None
    }
}
