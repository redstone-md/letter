use mail_parser::MessagePart;

/// These reverse the text after them, which lets `exe.pdf` be a program.
const DIRECTION_MARKS: &[char] = &[
    '\u{200e}', '\u{200f}', '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}',
    '\u{2067}', '\u{2068}', '\u{2069}',
];

/// A name that is safe to create on any system. The sender's name may hold a
/// path, and may be missing.
pub(super) fn file_name(part: &MessagePart<'_>, index: usize) -> String {
    let given = part.attachment_name().unwrap_or_default();
    let visible = given.replace(DIRECTION_MARKS, "");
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
        mime_guess::get_mime_extensions_str(&format!("{kind}/{subtype}"))?
            .first()
            .copied()
    });
    format!("attachment-{}.{}", index + 1, kind.unwrap_or("bin"))
}
