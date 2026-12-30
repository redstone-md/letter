//! The scale at the right of a long list: how far back it goes, and where the
//! screen stands in it.

use std::{cell::Cell, rc::Rc};

use chrono::Datelike;
use gpui::{
    AvailableSpace, Bounds, Context, HitboxBehavior, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Size, canvas, div, fill, point, prelude::*, px, size,
};
use rust_i18n::t;

use super::{
    ListPane,
    marks::{Mark, with_room},
};
use crate::shared::{
    dates::DateLabel,
    palette::Palette,
    ui::{TypeScale, dp},
};

/// With the names of months, and without them.
pub const WIDTH: f32 = 52.;
const NARROW: f32 = 10.;
const GAP: f32 = 22.;
const LABEL: f32 = 16.;
const THUMB: f32 = 5.;
/// Half a million lines would leave less than a pixel.
const SHORTEST: f32 = 26.;

/// Whether the pointer holds the scale.
#[derive(Clone, Default)]
pub struct Grip(Rc<Cell<bool>>);

impl ListPane {
    /// Beside a list with months it always takes its room, so that rows keep
    /// their width. `None` in a narrow list that is all in sight.
    pub(super) fn scale(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let is_long = self.place.shares().is_some();
        if !is_long && !self.has_scale(cx) {
            return None;
        }
        let has_names = self.has_scale(cx);
        let marks = if has_names && is_long {
            self.lines.marks()
        } else {
            Vec::new()
        };
        let palette = Palette::of(cx);
        let (list, grip, view) = (self.place.clone(), self.grip.clone(), cx.entity_id());
        let labels =
            move |bounds: Bounds<Pixels>, window: &mut gpui::Window, cx: &mut gpui::App| {
                let height = f32::from(bounds.size.height);
                let gap = f32::from(dp(GAP).to_pixels(window.rem_size()));
                let label = Size::new(
                    AvailableSpace::Definite(bounds.size.width - px(12.)),
                    AvailableSpace::Definite(dp(LABEL).to_pixels(window.rem_size())),
                );
                let names = with_room(&marks, gap / height.max(1.));
                let names = names.into_iter().map(|mark| {
                    let mut name = div()
                        .w_full()
                        .type_note()
                        .text_right()
                        .truncate()
                        .text_color(palette.muted)
                        .child(name_of(mark))
                        .into_any_element();
                    let origin = bounds.origin + point(px(0.), px(mark.share * height));
                    name.prepaint_as_root(origin, label, window, cx);
                    name
                });
                let names: Vec<_> = names.collect();
                (window.insert_hitbox(bounds, HitboxBehavior::Normal), names)
            };
        let scale = canvas(labels, move |bounds, (hitbox, mut names), window, cx| {
            for name in &mut names {
                name.paint(window, cx);
            }
            let Some(shares) = list.shares() else { return };
            window.paint_quad(
                fill(thumb(bounds, shares), palette.border_strong).corner_radii(px(3.)),
            );
            let go_to = {
                let list = list.clone();
                move |y: Pixels, cx: &mut gpui::App| {
                    list.go_to_share((y - bounds.top()) / bounds.size.height);
                    cx.notify(view);
                }
            };
            window.on_mouse_event({
                let (grip, go_to) = (grip.clone(), go_to.clone());
                move |event: &MouseDownEvent, phase, window, cx| {
                    let is_here = phase.bubble() && hitbox.is_hovered(window);
                    if is_here && event.button == MouseButton::Left {
                        grip.0.set(true);
                        go_to(event.position.y, cx);
                        cx.stop_propagation();
                    }
                }
            });
            if !grip.0.get() {
                return;
            }
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase.capture() && event.pressed_button == Some(MouseButton::Left) {
                    go_to(event.position.y, cx);
                    cx.stop_propagation();
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase.capture() {
                    grip.0.set(false);
                    cx.notify(view);
                }
            });
        });
        let width = if has_names { WIDTH } else { NARROW };
        Some(
            div()
                .id("scale")
                .role(gpui::Role::ScrollBar)
                .aria_label(t!("list.scale").into_owned())
                .w(dp(width))
                .h_full()
                .flex_none()
                .child(scale.size_full()),
        )
    }
}

fn thumb(bounds: Bounds<Pixels>, shares: std::ops::Range<f32>) -> Bounds<Pixels> {
    let height = f32::from(bounds.size.height);
    let length = ((shares.end - shares.start) * height).max(SHORTEST);
    // The end of the list is at the end of the scale, however short the thumb.
    let way = shares.start / (1. - (shares.end - shares.start)).max(f32::EPSILON);
    let top = way.clamp(0., 1.) * (height - length);
    Bounds::new(
        point(bounds.right() - px(THUMB + 3.), bounds.top() + px(top)),
        size(px(THUMB), px(length)),
    )
}

fn name_of(mark: Mark) -> String {
    if mark.is_year {
        mark.day.year().to_string()
    } else {
        DateLabel::of_day(mark.day).month()
    }
}
