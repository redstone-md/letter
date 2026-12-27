use std::time::{Duration, Instant};

use gpui::{App, Global, Hsla, Interpolate, Rgba, Task, hsla, rgb};
use letter_settings::{HexColor, Theme, ThemeKind};

const CROSSFADE: Duration = Duration::from_millis(180);
const FRAME: Duration = Duration::from_millis(12);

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
    pub sidebar: Hsla,
    pub sidebar_text: Hsla,
    pub sidebar_muted: Hsla,
    pub sidebar_selected: Hsla,
    is_dark: bool,
}

impl Global for Palette {}

impl Palette {
    pub fn of(cx: &App) -> Self {
        *cx.global::<Self>()
    }

    /// Recolours the whole window over a moment. Dropping the task stops it.
    pub fn change_to(self, cx: &mut App) -> Option<Task<()>> {
        let from = cx.try_global::<Self>().copied();
        let Some(from) = from.filter(|_| !cx.reduce_motion()) else {
            cx.set_global(self);
            cx.refresh_windows();
            return None;
        };
        Some(cx.spawn(async move |cx| {
            let started = Instant::now();
            loop {
                let progress = started.elapsed().div_duration_f32(CROSSFADE).min(1.);
                cx.update(|cx| {
                    cx.set_global(from.mix(self, progress));
                    cx.refresh_windows();
                });
                if progress >= 1. {
                    break;
                }
                cx.background_executor().timer(FRAME).await;
            }
        }))
    }

    fn mix(self, to: Self, progress: f32) -> Self {
        // Through RGB: between two hues, HSL would pass through a third one.
        macro_rules! mix {
            ($($field:ident),+ $(,)?) => {
                Self {
                    $($field: Rgba::interpolate(
                        self.$field.into(), to.$field.into(), progress,
                    ).into(),)+
                    is_dark: to.is_dark,
                }
            };
        }
        mix!(
            canvas,
            surface,
            raised,
            hover,
            selected,
            border,
            text,
            muted,
            accent,
            on_accent,
            signal,
            bubble,
            own_bubble,
            sidebar,
            sidebar_text,
            sidebar_muted,
            sidebar_selected,
        )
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
            sidebar: color(theme.sidebar.unwrap_or(theme.canvas)),
            sidebar_text: color(theme.sidebar_text.unwrap_or(theme.text)),
            sidebar_muted: color(theme.sidebar_muted.unwrap_or(theme.muted)),
            sidebar_selected: color(theme.sidebar_selected.unwrap_or(theme.selected)),
            is_dark: theme.kind == ThemeKind::Dark,
        }
    }
}
