//! Springs and entrances shared by the whole interface.
//!
//! Everything here follows `App::reduce_motion`: GPUI then draws the final
//! state at once.

use std::time::Duration;

use gpui::{
    AnimationElement, AnimationExt, App, Context, Div, ElementId, SpringAnimation, SpringConfig,
    SpringTarget, ease_out_quint, prelude::*, px,
};

/// Quick and without overshoot: hover, selection, layout.
const SNAPPY: SpringConfig = SpringConfig::new(560., 46., 1.);
/// Overshoots a little: switches and icons that react to a click.
const LIVELY: SpringConfig = SpringConfig::new(520., 27., 1.);
/// Calm: large surfaces.
const SOFT: SpringConfig = SpringConfig::new(300., 32., 1.);

const ENTRANCE: Duration = Duration::from_millis(320);
/// Time a closing surface stays mounted, so that it can be seen leaving.
const LEAVING: Duration = Duration::from_millis(260);

pub fn snappy<T: SpringTarget>(target: T) -> SpringAnimation<T> {
    SpringAnimation::new(SNAPPY).to(target)
}

pub fn lively<T: SpringTarget>(target: T) -> SpringAnimation<T> {
    SpringAnimation::new(LIVELY).to(target)
}

pub fn soft<T: SpringTarget>(target: T) -> SpringAnimation<T> {
    SpringAnimation::new(SOFT).to(target)
}

/// Fades an element in while it rises to its place. A new `id` replays it.
pub fn enter(
    element: Div,
    id: impl Into<ElementId>,
    delay: Duration,
    rise: f32,
) -> AnimationElement<Div> {
    let total = delay + ENTRANCE;
    let waiting = delay.as_secs_f32() / total.as_secs_f32();
    let ease = ease_out_quint();
    element
        .relative()
        .with_animation(id, gpui::Animation::new(total), move |element, progress| {
            let shown = ease(((progress - waiting) / (1. - waiting)).clamp(0., 1.));
            element.opacity(shown).top(px((1. - shown) * rise))
        })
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
