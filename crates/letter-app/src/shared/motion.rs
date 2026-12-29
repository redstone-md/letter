//! Springs and entrances shared by the whole interface.
//!
//! Three rules hold everywhere. A key acts in the next frame, so nothing moves
//! after a key press. Every move ends; there is no loop. `App::reduce_motion`
//! is followed: GPUI then draws the final state at once.

use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, App, Context, Div, SpringAnimation, SpringConfig,
    SpringPlayback, SpringTarget, Window, ease_out_quint, prelude::*,
};

/// Critically damped, at rest after about 120 ms.
const QUICK: SpringConfig = SpringConfig::new(3000., 110., 1.);

/// The odd sheets part from the pack.
pub const PARTING: Duration = Duration::from_millis(620);

const ENTRANCE: Duration = Duration::from_millis(120);
/// Time a closing surface stays mounted, so that it can be seen leaving.
const LEAVING: Duration = Duration::from_millis(140);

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

/// How long to keep what a closing surface shows.
pub fn leaving_time(cx: &App) -> Duration {
    if cx.reduce_motion() {
        Duration::ZERO
    } else {
        LEAVING
    }
}
