//! Colours of figures, made from the desk they stand on.

use gpui::Hsla;

use crate::shared::palette::{Palette, mix};

/// Paper that lies on the desk, lit from the upper left.
#[derive(Debug, Clone, Copy)]
pub struct Tones {
    /// Whole sheets that are looked at, from light to shade.
    pub paper: Hsla,
    pub paper_shade: Hsla,
    /// The gap between two sheets.
    pub gap: Hsla,
    /// The side that turns away from the light.
    pub side: Hsla,
    pub side_light: Hsla,
    /// Sheets among many, by how much they matter.
    pub ordinary: Hsla,
    pub aside: Hsla,
    pub floor: Hsla,
    pub sun: Hsla,
    pub sun_side: Hsla,
    /// Outlines yellow on yellow.
    pub sun_line: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
}

impl Tones {
    pub fn of(palette: &Palette) -> Self {
        let (text, muted, desk) = (palette.desk_text, palette.desk_muted, palette.desk);
        // On a pale desk white paper needs more shade to stand out.
        let is_pale = desk.l > 0.5;
        let light = if is_pale { gpui::white() } else { text };
        let shade = if is_pale { 0.55 } else { 0.95 };
        Self {
            paper: light,
            paper_shade: mix(light, muted, shade),
            gap: mix(muted, desk, 0.5),
            side: mix(muted, desk, 0.45),
            side_light: mix(muted, light, if is_pale { 0.4 } else { 0.1 }),
            ordinary: mix(text, muted, 0.45),
            aside: mix(muted, desk, 0.35),
            floor: mix(
                palette.desk_end,
                gpui::black(),
                if is_pale { 0.08 } else { 0.3 },
            ),
            sun: palette.sun,
            sun_side: palette.sun_side,
            sun_line: palette.on_sun,
            text,
            muted,
        }
    }
}
