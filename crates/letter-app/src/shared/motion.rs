//! Springs and entrances shared by the whole interface.
//!
//! Three rules hold everywhere. A key acts in the next frame, so nothing moves
//! after a key press. Every move ends; the one loop is `waiting`, and only
//! `shared/ui/working.rs` may use it. `App::reduce_motion` is followed: GPUI
//! then draws the final state at once.

use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, App, Context, Div, PowerMode, SpringAnimation,
    SpringConfig, SpringPlayback, SpringTarget, Svg, TimedTransformation, Transformation, Window,
    ease_out_quint, prelude::*,
};

use super::figures::Level;

/// Critically damped, at rest after about 120 ms.
const QUICK: SpringConfig = SpringConfig::new(3000., 110., 1.);

/// The odd sheets part from the pack.
pub const PARTING: Duration = Duration::from_millis(620);

const ENTRANCE: Duration = Duration::from_millis(120);
/// Time a closing surface stays mounted, so that it can be seen leaving.
const LEAVING: Duration = Duration::from_millis(140);

/// One turn of a mark that waits, and how often it moves in a second.
const TURN: Duration = Duration::from_millis(1200);
const TURNING_RATE: f32 = 15.;
/// The same where nobody looks, or where the battery counts: it only fades.
const FADE: Duration = Duration::from_secs(2);
const FADING_RATE: f32 = 4.;
const FAINT: f32 = 0.45;

/// Moves a value to its target, or puts it there at once after a key press.
pub fn quick<T: SpringTarget>(target: T, window: &Window) -> SpringAnimation<T> {
    let playback = if window.last_input_was_keyboard() {
        SpringPlayback::Completed
    } else {
        SpringPlayback::Running
    };
    SpringAnimation::new(QUICK).to(target).playback(playback)
}

/// Fades new content in, if the pointer asked for it.
#[derive(Debug, Default)]
pub struct Entrance {
    shown: Option<usize>,
    moves: bool,
}

impl Entrance {
    /// `content` tells one content from the next. The first one just stands
    /// there.
    pub fn show(&mut self, element: Div, content: usize, window: &Window) -> AnyElement {
        if self.shown != Some(content) {
            self.moves = self.shown.is_some() && !window.last_input_was_keyboard();
            self.shown = Some(content);
        }
        if !self.moves {
            return element.into_any_element();
        }
        let fade = Animation::new(ENTRANCE).with_easing(ease_out_quint());
        element
            .with_animation(("entrance", content), fade, Styled::opacity)
            .into_any_element()
    }
}

/// Keeps a closed surface mounted until its exit has played.
#[derive(Debug, Default)]
pub struct Presence {
    is_open: bool,
    is_mounted: bool,
    changes: usize,
}

impl Presence {
    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn is_mounted(&self) -> bool {
        self.is_mounted
    }

    /// `field` finds this value again in the view that owns it.
    pub fn set<V: 'static>(&mut self, open: bool, field: fn(&mut V) -> &mut Self, cx: &Context<V>) {
        if open == self.is_open {
            return;
        }
        self.is_open = open;
        self.changes += 1;
        if open {
            self.is_mounted = true;
            return;
        }
        let change = self.changes;
        cx.spawn(async move |view, cx| {
            cx.background_executor().timer(LEAVING).await;
            view.update(cx, |view, cx| {
                let presence = field(view);
                if presence.changes == change {
                    presence.is_mounted = false;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }
}

/// Moves a mark for as long as it is painted. The window presents the scene that
/// it has, and draws nothing. Without the limit of its rate it would do that at
/// every refresh of the screen.
pub fn waiting(mark: Svg, window: &Window, cx: &App) -> Svg {
    let specs = window.gpu_specs();
    // There every picture costs the processor: remote desktops, no driver.
    let is_emulated = specs.is_some_and(|specs| specs.is_software_emulated);
    if cx.reduce_motion() || is_emulated && !Level::is_forced() {
        return mark;
    }
    let is_watched = window.is_window_active() && cx.power_mode() != PowerMode::LowPower;
    mark.with_timed_transformation(if is_watched {
        TimedTransformation::rotation(TURN, Transformation::default()).with_max_fps(TURNING_RATE)
    } else {
        TimedTransformation::new(FADE)
            .from(Transformation::alpha(FAINT))
            .to(Transformation::default())
            .alternate()
            .with_max_fps(FADING_RATE)
    })
}

/// How long to keep what a closing surface shows.
pub fn leaving_time(cx: &App) -> Duration {
    if cx.reduce_motion() {
        Duration::ZERO
    } else {
        LEAVING
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    /// A loop that draws costs a third of a core, and one that nobody ends
    /// goes on all day.
    #[test]
    fn there_is_one_door_to_a_loop() {
        let mut folders = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
        let loops = [
            ".with_timed_transformation(",
            ".repeat()",
            ".repeat_synced()",
        ];
        let mut found = Vec::new();
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).expect("the sources") {
                let path = entry.expect("a file").path();
                if path.is_dir() {
                    folders.push(path);
                } else if let Ok(text) = fs::read_to_string(&path) {
                    let code = text.split("#[cfg(test)]").next().unwrap_or_default();
                    let used = loops.iter().filter(|it| code.contains(**it));
                    found.extend(used.map(|it| (path.clone(), *it)));
                }
            }
        }
        let [(path, used)] = found.as_slice() else {
            panic!("{found:?}");
        };
        assert!(path.ends_with("shared/motion.rs"), "{path:?}");
        assert_eq!(*used, loops[0]);
    }
}
