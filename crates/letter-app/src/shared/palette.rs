use std::time::{Duration, Instant};

use gpui::{App, Background, Global, Hsla, Interpolate, Rgba, Task, linear_color_stop};
use letter_settings::{HexColor, Theme, ThemeKind};

const CROSSFADE: Duration = Duration::from_millis(120);
const FRAME: Duration = Duration::from_millis(12);

/// The active theme, converted to GPUI colours.
///
/// Yellow (`sun`) means "waits for me" and nothing else. Blue (`accent`) is
/// what can be acted on, red (`signal`) is what is lost or in danger. None of
/// them stands without a shape or a word beside it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    /// Pages and cards: the sheet of paper on the desk.
    pub surface: Hsla,
    pub raised: Hsla,
    pub hover: Hsla,
    pub selected: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    /// Outlines of controls. Too pale for text.
    pub bar: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub ink: Hsla,
    pub quiet: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub on_accent: Hsla,
    pub signal: Hsla,
    pub signal_background: Hsla,
    pub bubble: Hsla,
    pub own_bubble: Hsla,

    pub sun: Hsla,
    pub on_sun: Hsla,
    /// The shaded side of a yellow object.
    pub sun_side: Hsla,
    /// Outlines yellow on paper, where it would hardly be seen.
    pub sun_edge: Hsla,
    /// Marks the words of a mail that a fact was read from.
    pub pen: Hsla,
    pub pen_active: Hsla,

    /// What the sheet lies on, from top to bottom.
    pub desk: Hsla,
    pub desk_end: Hsla,
    pub desk_text: Hsla,
    pub desk_muted: Hsla,
    pub desk_selected: Hsla,
    pub desk_hover: Hsla,
    pub desk_line: Hsla,
    pub desk_signal: Hsla,
    pub desk_focus: Hsla,
    pub compose: Hsla,
    pub compose_hover: Hsla,
    /// Notes and tooltips that float for a moment.
    pub note: Hsla,
    /// The bar below a list about its ticked rows, and what is written on it.
    pub bulk: Hsla,
    pub on_bulk: Hsla,
    pub bulk_muted: Hsla,

    /// Dims the page behind a dialog.
    pub scrim: Hsla,
    pub shadow: Hsla,
}

impl Global for Palette {}

macro_rules! each_color {
    ($callback:ident) => {
        $callback!(
            surface,
            raised,
            hover,
            selected,
            border,
            border_strong,
            bar,
            text,
            muted,
            ink,
            quiet,
            accent,
            accent_hover,
            on_accent,
            signal,
            signal_background,
            bubble,
            own_bubble,
            sun,
            on_sun,
            sun_side,
            sun_edge,
            pen,
            pen_active,
            desk,
            desk_end,
            desk_text,
            desk_muted,
            desk_selected,
            desk_hover,
            desk_line,
            desk_signal,
            desk_focus,
            compose,
            compose_hover,
            note,
            bulk,
            on_bulk,
            bulk_muted,
            scrim,
            shadow
        )
    };
}

impl Palette {
    pub fn of(cx: &App) -> Self {
        *cx.global::<Self>()
    }

    /// The desk as one surface.
    pub fn desk_fill(&self) -> Background {
        gpui::linear_gradient(
            180.,
            linear_color_stop(self.desk, 0.),
            linear_color_stop(self.desk_end, 1.),
        )
    }

    /// Recolours the whole window over a moment. Dropping the task stops it.
    pub fn change_to(self, cx: &mut App) -> Option<Task<()>> {
        let from = cx.try_global::<Self>().copied();
        let Some(from) = from.filter(|from| *from != self && !cx.reduce_motion()) else {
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
        macro_rules! mix_all {
            ($($field:ident),+) => {
                Self { $($field: mix(self.$field, to.$field, progress),)+ }
            };
        }
        each_color!(mix_all)
    }
}

/// Through RGB: between two hues, HSL would pass through a third one.
pub fn mix(from: Hsla, to: Hsla, share: f32) -> Hsla {
    Rgba::interpolate(from.into(), to.into(), share).into()
}

impl From<&Theme> for Palette {
    fn from(theme: &Theme) -> Self {
        let is_dark = theme.kind == ThemeKind::Dark;
        let by_kind = |light: u32, dark: u32| color(if is_dark { dark } else { light });
        let hex = |hex: HexColor| color(hex.0);
        let or = |chosen: Option<HexColor>, derived: Hsla| chosen.map_or(derived, hex);

        let (surface, text, muted) = (hex(theme.surface), hex(theme.text), hex(theme.muted));
        let (border, accent) = (hex(theme.border), hex(theme.accent));
        let signal = hex(theme.signal);
        let desk = hex(theme.sidebar.unwrap_or(theme.canvas));
        let desk_text = hex(theme.sidebar_text.unwrap_or(theme.text));
        // A theme without desk colours may have a pale one.
        let desk_is_pale = desk.l > 0.5;
        let compose = or(theme.compose, under_white(accent));
        let bulk = or(theme.selection_bar, under_white(desk));
        let on_bulk = if desk_is_pale {
            gpui::white()
        } else {
            desk_text
        };
        Self {
            surface,
            raised: hex(theme.raised),
            hover: hex(theme.hover),
            selected: hex(theme.selected),
            border,
            border_strong: or(theme.border_strong, mix(border, text, 0.2)),
            bar: or(theme.bar, mix(surface, text, 0.5)),
            text,
            muted,
            ink: or(theme.ink, mix(muted, text, 0.5)),
            quiet: or(theme.quiet, mix(border, muted, 0.4)),
            accent,
            accent_hover: or(theme.accent_hover, mix(accent, text, 0.18)),
            on_accent: hex(theme.on_accent),
            signal,
            signal_background: or(theme.signal_background, mix(surface, signal, 0.1)),
            bubble: hex(theme.bubble),
            own_bubble: hex(theme.own_bubble),
            sun: color(0xff_c6_29),
            on_sun: color(0x14_1d_38),
            sun_side: by_kind(0xd9_9a_00, 0xb9_82_00),
            sun_edge: by_kind(0x8a_62_00, 0xff_c6_29),
            pen: by_kind(0xff_e0_7a, 0x6b_54_10),
            pen_active: by_kind(0xff_d2_3f, 0x7f_62_0b),
            desk,
            desk_end: or(theme.sidebar_end, mix(desk, gpui::black(), 0.12)),
            desk_text,
            desk_muted: hex(theme.sidebar_muted.unwrap_or(theme.muted)),
            desk_selected: hex(theme.sidebar_selected.unwrap_or(theme.selected)),
            desk_hover: desk_text.opacity(0.07),
            desk_line: desk_text.opacity(0.14),
            desk_signal: if desk_is_pale {
                signal
            } else {
                color(0xff_b3_b7)
            },
            desk_focus: if desk_is_pale {
                accent
            } else {
                color(0x9d_b8_ff)
            },
            compose,
            compose_hover: mix(compose, gpui::white(), 0.08),
            note: or(theme.note, under_white(accent)),
            bulk,
            on_bulk,
            bulk_muted: mix(on_bulk, bulk, 0.3),
            scrim: if is_dark {
                color(0x04_07_14).opacity(0.6)
            } else {
                color(0x0b_12_30).opacity(0.4)
            },
            shadow: if is_dark {
                gpui::black()
            } else {
                color(0x0b_12_30)
            },
        }
    }
}

/// The same hue, dark enough for white words on it.
fn under_white(color: Hsla) -> Hsla {
    Hsla {
        l: color.l.min(0.32),
        ..color
    }
}

fn color(hex: u32) -> Hsla {
    gpui::rgb(hex).into()
}
