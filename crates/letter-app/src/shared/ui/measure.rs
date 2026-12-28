use gpui::{BoxShadow, FontWeight, Hsla, Rems, Styled, point, px};

use crate::shared::palette::Palette;

/// Pixels at the usual text size. They grow with the text size of the settings.
pub const fn dp(pixels: f32) -> Rems {
    Rems(pixels / 16.)
}

/// The four text sizes of Letter. There is no fifth one.
pub trait TypeScale: Styled + Sized {
    /// Notes, key hints, times.
    fn type_note(self) -> Self {
        self.text_size(dp(12.)).line_height(dp(16.))
    }

    /// Rows, labels and buttons.
    fn type_body(self) -> Self {
        self.text_size(dp(14.)).line_height(dp(20.))
    }

    /// Letters, which are read rather than scanned.
    fn type_letter(self) -> Self {
        self.text_size(dp(16.)).line_height(dp(26.))
    }

    /// The heading of a section, a dialog or a pane: a list that stands beside
    /// what it opens. It begins where the rows of the pane begin.
    fn type_heading(self) -> Self {
        self.text_size(dp(16.))
            .line_height(dp(24.))
            .font_weight(FontWeight::SEMIBOLD)
    }

    /// The heading of a page that has the window for itself, 24 from its edge,
    /// or of a mail.
    fn type_title(self) -> Self {
        self.text_size(dp(22.))
            .line_height(dp(28.))
            .font_weight(FontWeight::SEMIBOLD)
    }
}

impl<T: Styled> TypeScale for T {}

/// A ring around what the keyboard is on. Unlike a border it moves nothing.
/// A gap in the colour of the ground keeps it apart from the element. It is
/// drawn as a filled shape below the element, which needs a fill itself.
pub fn focus_ring(color: Hsla, ground: Hsla) -> Vec<BoxShadow> {
    vec![ring(color, 3.), ring(ground, 1.)]
}

/// The same inside the element, for rows that touch their neighbours and for
/// elements without a fill.
pub fn inner_ring(color: Hsla) -> Vec<BoxShadow> {
    vec![ring(color, 2.).inset()]
}

/// The one shadow, for what floats above the sheet.
pub fn float_shadow(palette: Palette) -> Vec<BoxShadow> {
    let shade = |y, blur, opacity| BoxShadow {
        color: palette.shadow.opacity(opacity),
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(0.),
        inset: false,
    };
    vec![
        shade(1., 2., 0.12),
        shade(12., 32., 0.22),
        ring(palette.border_strong, 1.),
    ]
}

fn ring(color: Hsla, width: f32) -> BoxShadow {
    BoxShadow::new(px(0.), px(0.), color).spread_radius(px(width))
}
