//! How much a figure may do, decided anew for every picture.

use std::{sync::LazyLock, time::Duration};

use gpui::{App, Global, PowerMode, Window};

/// A picture that takes longer than this disturbs typing and scrolling.
const PATIENCE: Duration = Duration::from_millis(12);

/// The three levels of a figure. The facts are the same in all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Full,
    /// The same picture, but it changes at once. Without a graphics card, on
    /// battery saving, in a window nobody works in, and after slow pictures.
    Calm,
    /// Flat and still: the user switched motion off.
    None,
}

/// Remembers slow pictures. Two in a row, and nothing moves until the restart.
#[derive(Debug, Default)]
struct Pace {
    slow_in_a_row: u8,
    is_calm: bool,
}

impl Global for Pace {}

impl Pace {
    fn note(&mut self, took: Duration) {
        self.slow_in_a_row = if took > PATIENCE {
            self.slow_in_a_row.saturating_add(1)
        } else {
            0
        };
        if self.slow_in_a_row == 2 && !self.is_calm {
            self.is_calm = true;
            tracing::warn!(?took, "figures are slow here and stop moving");
        }
    }
}

/// `LETTER_FIGURES=full` moves them where the graphics card seems to be missing
/// or slow: some remote desktops say so, and so does a computer without a
/// screen that takes pictures of Letter.
static IS_FORCED: LazyLock<bool> =
    LazyLock::new(|| std::env::var_os("LETTER_FIGURES").is_some_and(|it| it == "full"));

impl Level {
    pub fn is_forced() -> bool {
        *IS_FORCED
    }

    pub fn of(window: &Window, cx: &App) -> Self {
        let is_emulated = window
            .gpu_specs()
            .is_some_and(|specs| specs.is_software_emulated);
        if cx.reduce_motion() {
            Self::None
        } else if Self::is_forced() {
            Self::Full
        } else if is_emulated
            || !window.is_window_active()
            || cx.power_mode() == PowerMode::LowPower
            || cx.try_global::<Pace>().is_some_and(|pace| pace.is_calm)
        {
            Self::Calm
        } else {
            Self::Full
        }
    }

    pub fn is_flat(self) -> bool {
        self == Self::None
    }

    /// Every figure tells how long its picture took.
    pub fn note(took: Duration, cx: &mut App) {
        cx.default_global::<Pace>().note(took);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_slow_picture_is_forgiven_and_two_are_not() {
        let (slow, quick) = (Duration::from_millis(20), Duration::from_millis(1));
        let mut pace = Pace::default();
        for took in [slow, quick, slow] {
            pace.note(took);
        }
        assert!(!pace.is_calm);
        pace.note(slow);
        pace.note(quick);
        assert!(pace.is_calm);
    }
}
