use gpui::{App, Global, Hsla, hsla, rgb};
use letter_settings::{HexColor, Theme, ThemeKind};

/// The active theme, converted to GPUI colours.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub canvas: Hsla,
    pub surface: Hsla,
    pub raised: Hsla,
    pub hover: Hsla,
    pub selected: Hsla,
    pub border: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    pub on_accent: Hsla,
    pub signal: Hsla,
    pub bubble: Hsla,
    pub own_bubble: Hsla,
    is_dark: bool,
}

impl Global for Palette {}

impl Palette {
    pub fn of(cx: &App) -> Self {
        *cx.global::<Self>()
    }

    /// A stable colour for a person or an account, readable under white text.
    pub fn identity(&self, key: &str) -> Hsla {
        let hash = key.bytes().fold(17_u32, |hash, byte| {
            hash.wrapping_mul(31).wrapping_add(u32::from(byte))
        });
        let hue = (hash % 360) as f32 / 360.0;
        let lightness = if self.is_dark { 0.42 } else { 0.38 };
        hsla(hue, 0.42, lightness, 1.0)
    }
}

impl From<&Theme> for Palette {
    fn from(theme: &Theme) -> Self {
        let color = |hex: HexColor| Hsla::from(rgb(hex.0));
        Self {
            canvas: color(theme.canvas),
            surface: color(theme.surface),
            raised: color(theme.raised),
            hover: color(theme.hover),
            selected: color(theme.selected),
            border: color(theme.border),
            text: color(theme.text),
            muted: color(theme.muted),
            accent: color(theme.accent),
            on_accent: color(theme.on_accent),
            signal: color(theme.signal),
            bubble: color(theme.bubble),
            own_bubble: color(theme.own_bubble),
            is_dark: theme.kind == ThemeKind::Dark,
        }
    }
}
