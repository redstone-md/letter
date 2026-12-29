use std::{cell::RefCell, rc::Rc, time::Instant};

use gpui::{
    App, DispatchPhase, Div, EntityId, HitboxBehavior, Hsla, ListState, Pixels, ScrollDelta,
    ScrollEvent, ScrollHandle, UniformListScrollHandle, Window, canvas, div, linear_color_stop,
    point, prelude::*, px,
};

/// Share of the remaining distance covered per second, as an exponent.
const GLIDE_SPEED: f32 = 17.;
/// The part of a page that Page Down moves.
const PAGE: f32 = 0.85;
/// The height of the edge that says that more is below.
const FADE: Pixels = px(28.);

/// Something that can be moved by a distance. Positive moves towards the end.
pub(super) trait Scrollable {
    /// Returns false at the edge, when nothing moved.
    fn scroll_by(&self, distance: Pixels) -> bool;

    /// How much is hidden below the lower edge.
    fn below(&self) -> Pixels;

    /// How much is shown at once.
    fn height(&self) -> Pixels;
}

impl Scrollable for ScrollHandle {
    fn scroll_by(&self, distance: Pixels) -> bool {
        let offset = self.offset();
        let y = (offset.y - distance).clamp(-self.max_offset().y, px(0.));
        self.set_offset(point(offset.x, y));
        y != offset.y
    }

    fn below(&self) -> Pixels {
        self.max_offset().y + self.offset().y
    }

    fn height(&self) -> Pixels {
        self.bounds().size.height
    }
}

impl Scrollable for UniformListScrollHandle {
    fn scroll_by(&self, distance: Pixels) -> bool {
        let handle = self.0.borrow().base_handle.clone();
        handle.scroll_by(distance)
    }

    fn below(&self) -> Pixels {
        self.0.borrow().base_handle.below()
    }

    fn height(&self) -> Pixels {
        self.0.borrow().base_handle.height()
    }
}

impl Scrollable for ListState {
    fn scroll_by(&self, distance: Pixels) -> bool {
        let before = self.scroll_px_offset_for_scrollbar();
        // A list that shows its end counts from below the last row. From there
        // a small step only leads back to the end.
        let is_at_end = self.logical_scroll_top().item_ix >= self.item_count();
        if is_at_end && distance > px(0.) {
            return false;
        }
        let hidden = if is_at_end {
            self.viewport_bounds().size.height
        } else {
            px(0.)
        };
        Self::scroll_by(self, distance - hidden);
        self.scroll_px_offset_for_scrollbar() != before
    }

    fn below(&self) -> Pixels {
        self.max_offset_for_scrollbar().y + self.scroll_px_offset_for_scrollbar().y
    }

    fn height(&self) -> Pixels {
        self.viewport_bounds().size.height
    }
}

#[derive(Default)]
struct Glide {
    remaining: Pixels,
    last_frame: Option<Instant>,
}

/// Turns the steps of a mouse wheel into a glide. Touchpads already send small
/// distances with their own momentum, so they are left alone.
#[derive(Clone)]
pub struct SmoothScroll {
    target: Rc<dyn Scrollable>,
    glide: Rc<RefCell<Glide>>,
}

impl SmoothScroll {
    pub fn new(handle: &ScrollHandle) -> Self {
        Self::over(handle.clone())
    }

    pub fn uniform(handle: &UniformListScrollHandle) -> Self {
        Self::over(handle.clone())
    }

    pub fn list(state: &ListState) -> Self {
        Self::over(state.clone())
    }

    pub(super) fn over(target: impl Scrollable + 'static) -> Self {
        Self {
            target: Rc::new(target),
            glide: Rc::default(),
        }
    }

    pub fn stop(&self) {
        *self.glide.borrow_mut() = Glide::default();
    }

    /// Page Down and Page Up. A part of the old page stays in sight.
    pub fn turn_page(&self, forward: bool, view: EntityId, window: &Window, cx: &App) {
        let page = self.target.height() * PAGE;
        self.glide_by(if forward { page } else { -page }, view, window, cx);
    }

    /// Glides by a distance, added to what is left of the current glide.
    pub fn glide_by(&self, distance: Pixels, view: EntityId, window: &Window, cx: &App) {
        if cx.reduce_motion() {
            self.target.scroll_by(distance);
            return;
        }
        let mut glide = self.glide.borrow_mut();
        // Turning the wheel back must answer at once.
        if (glide.remaining > px(0.)) != (distance > px(0.)) {
            glide.remaining = px(0.);
        }
        glide.remaining += distance;
        if glide.last_frame.is_none() {
            glide.last_frame = Some(Instant::now());
            drop(glide);
            self.clone().schedule(view, window);
        }
    }

    fn schedule(self, view: EntityId, window: &Window) {
        window.on_next_frame(move |window, cx| {
            if self.advance() {
                self.schedule(view, window);
            }
            cx.notify(view);
        });
    }

    /// Moves one frame further; false when the glide is over.
    fn advance(&self) -> bool {
        let mut glide = self.glide.borrow_mut();
        let Some(last) = glide.last_frame.replace(Instant::now()) else {
            return false;
        };
        let share = 1. - (-GLIDE_SPEED * last.elapsed().as_secs_f32()).exp();
        let is_last = glide.remaining.abs() < px(0.5);
        let step = if is_last {
            glide.remaining
        } else {
            glide.remaining * share
        };
        glide.remaining -= step;
        let moved = self.target.scroll_by(step);
        if is_last || !moved {
            *glide = Glide::default();
            return false;
        }
        true
    }

    /// `wrap`, and the lower edge fades into `ground` while more is below it: a
    /// row that is cut in half looks like the last one.
    pub fn wrap_faded(&self, content: impl IntoElement, ground: Hsla) -> Div {
        let scroll = self.clone();
        self.wrap(content).child(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    if scroll.target.below() > px(1.) {
                        let fade = gpui::linear_gradient(
                            180.,
                            linear_color_stop(ground.opacity(0.), 0.),
                            linear_color_stop(ground, 1.),
                        );
                        window.paint_quad(gpui::fill(bounds, fade));
                    }
                },
            )
            .absolute()
            .bottom_0()
            .left_0()
            .w_full()
            .h(FADE),
        )
    }

    /// Wraps the scrolled content.
    pub fn wrap(&self, content: impl IntoElement) -> Div {
        let scroll = self.clone();
        div().relative().size_full().child(content).child(
            canvas(
                |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                move |_, hitbox, window, _| {
                    let view = window.current_view();
                    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                        let ScrollDelta::Lines(_) = event.delta else {
                            return;
                        };
                        if phase == DispatchPhase::Capture && hitbox.should_handle_scroll(window) {
                            let delta = event.delta.pixel_delta(window.line_height());
                            scroll.glide_by(-delta.y, view, window, cx);
                            cx.stop_propagation();
                        }
                    });
                },
            )
            .absolute()
            .inset_0(),
        )
    }
}
