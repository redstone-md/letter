/// Colours as `0xRRGGBB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageColors {
    pub background: u32,
    pub text: u32,
    pub link: u32,
    /// Under words that were marked.
    pub pen: u32,
    /// Under the ones that are pointed at.
    pub pen_active: u32,
}

impl PageColors {
    /// What senders design for.
    pub(crate) const PAPER: Self = Self {
        background: 0xffffff,
        text: 0x1a1a1a,
        link: 0x1a56c4,
        pen: 0xffe07a,
        pen_active: 0xffd23f,
    };
    /// A part of a design with light letters on a dark ground.
    pub(crate) const NIGHT: Self = Self {
        background: 0x151b30,
        text: 0xe9eeff,
        link: 0x93b3ff,
        pen: 0x6b5410,
        pen_active: 0x7f620b,
    };
}

/// How a page fits into its surroundings.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    /// Width on screen, in logical pixels.
    pub width: f32,
    /// Device pixels per logical pixel.
    pub scale: f32,
    pub font_family: String,
    pub font_size: f32,
    /// Used only by messages that bring no colours of their own.
    pub colors: PageColors,
}

/// Rules under the sender's own. Transitions would start halfway through,
/// because pages are drawn once and not on a clock.
const BASE: &str = "
    * { transition: none !important; animation: none !important; }
    /* The window has no height of its own, so a share of it would cut the mail. */
    html { height: auto !important; }
    html, body { overflow: visible !important; }
    iframe, object, embed, video, audio, form input, form textarea, form select
        { display: none !important; }
    img { max-width: 100%; }
    table[border]:not([border=\"0\"]) > * > tr > *
        { border: 1px solid #b9c2d3; padding: 3px 6px; }
    pre { white-space: pre-wrap; }
    blockquote { margin: 8px 0; padding-left: 12px; border-left: 2px solid #b9c2d3; }
";

/// Earlier messages that mail clients repeat below an answer.
const QUOTES: &str = "
    .gmail_quote, .gmail_quote_container, .yahoo_quoted, .moz-cite-prefix,
    blockquote[type=cite], #appendonsend ~ *, #divRplyFwdMsg, #divRplyFwdMsg ~ *,
    #mail-editor-reference-message-container
        { display: none !important; }
";

/// Whether the sender chose colours. Such a message is shown on white paper:
/// recolouring half of a design makes text unreadable.
pub(crate) fn is_designed(markup: &str) -> bool {
    let markup = markup.to_ascii_lowercase();
    ["background", "bgcolor", "color:", "color=", "color :"]
        .iter()
        .any(|sign| markup.contains(sign))
}

pub(crate) fn has_quotes(markup: &str) -> bool {
    [
        "gmail_quote",
        "yahoo_quoted",
        "moz-cite-prefix",
        "type=\"cite\"",
        "appendonsend",
        "divRplyFwdMsg",
        "mail-editor-reference-message-container",
    ]
    .iter()
    .any(|sign| markup.contains(sign))
}

impl Look {
    pub(crate) fn colors_for(&self, is_designed: bool) -> PageColors {
        if is_designed {
            PageColors::PAPER
        } else {
            self.colors
        }
    }

    pub(crate) fn stylesheet(&self, is_designed: bool, hides_quotes: bool) -> String {
        let PageColors { text, link, .. } = self.colors_for(is_designed);
        // A design relies on the usual line height, a letter only on ours.
        let (margin, line_height) = if is_designed {
            ("16px", "normal")
        } else {
            ("0", "1.55")
        };
        format!(
            "{BASE}{quotes}
            body {{ margin: {margin}; color: #{text:06x}; line-height: {line_height};
                font-family: '{family}', sans-serif; font-size: {size}px; }}
            a:any-link {{ color: #{link:06x}; }}",
            quotes = if hides_quotes { QUOTES } else { "" },
            family = self.font_family,
            size = self.font_size,
        )
    }
}
