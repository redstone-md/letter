use mail_parser::MessagePart;

use super::tidy::one_line;

/// A name that is safe to create on any system. The sender's name may hold a
/// path, and may be missing.
pub(super) fn file_name(part: &MessagePart<'_>, index: usize) -> String {
    let given = part.attachment_name().unwrap_or_default();
    let visible = one_line(given);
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
