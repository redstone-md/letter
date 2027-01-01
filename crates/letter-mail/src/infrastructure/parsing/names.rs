use std::borrow::Cow;

use mail_parser::{MessageParser, MessagePart};

use super::{charset::declared_in, headers::in_utf8, tidy::one_line, words::repaired};

/// The name as the sender meant it, also when its letters are not marked.
fn given_name<'p>(part: &'p MessagePart<'_>) -> Cow<'p, str> {
    let given = part.attachment_name().unwrap_or_default();
    if !given.contains(char::REPLACEMENT_CHARACTER) {
        return Cow::Borrowed(given);
    }
    let block = in_utf8(part.raw_headers(), declared_in(part));
    let block = [&repaired(&block), b"\r\n".as_slice()].concat();
    let parsed = MessageParser::new().parse_headers(&block);
    let name = parsed.and_then(|parsed| Some(parsed.root_part().attachment_name()?.to_owned()));
    name.map_or(Cow::Borrowed(given), Cow::Owned)
}

/// A name that is safe to create on any system. The sender's name may hold a
/// path, and may be missing.
pub(super) fn file_name(part: &MessagePart<'_>, index: usize) -> String {
    let visible = one_line(&given_name(part));
    // A path keeps its last component, as other mail clients do.
    let last = visible.rsplit(['/', '\\']).next().unwrap_or_default();
    let options = sanitize_filename::Options {
        windows: true,
        truncate: true,
        replacement: "_",
    };
    let name = sanitize_filename::sanitize_with_options(last.trim(), options);
    if !name.is_empty() {
        return name;
    }
    let kind = part.content_type().and_then(|kind| {
        let (kind, subtype) = (kind.ctype(), kind.subtype()?);
        if kind.eq_ignore_ascii_case("message") {
            return Some("eml");
        }
        // The list of known extensions begins with ".asm".
        if part.is_content_type("text", "plain") {
            return Some("txt");
        }
        mime_guess::get_mime_extensions_str(&format!("{kind}/{subtype}"))?
            .first()
            .copied()
    });
    format!("attachment-{}.{}", index + 1, kind.unwrap_or("bin"))
}
