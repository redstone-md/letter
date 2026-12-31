//! The card of a stop, its arrow and the ring around what is meant.

use gpui::{
    AnyElement, Bounds, Context, Div, FontWeight, PathBuilder, Pixels, Point, Window, canvas, div,
    point, prelude::*, px,
};
use rust_i18n::t;

use super::{Target, Tour, target};
use crate::{
    session::{Session, TourStop},
    shared::{
        keys::shortcut,
        palette::Palette,
        ui::{Button, TypeScale, dp, float_shadow, focus_ring, inner_ring},
    },
};

const WIDTH: f32 = 324.;
const ARROW: f32 = 6.;
/// To the edges of the window.
const EDGE: f32 = 8.;

/// On which side of the target the card stands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Below,
    Above,
    Right,
}

/// The card and its arrow in the window.
struct Spot {
    at: Point<Pixels>,
    arrow: Option<(Side, Pixels)>,
}

/// Beside the target where there is room, and never outside of the window.
fn spot(
    target: Bounds<Pixels>,
    card: gpui::Size<Pixels>,
    window: gpui::Size<Pixels>,
    side: Side,
    unit: f32,
) -> Spot {
    let gap = px((ARROW + 8.) * unit);
    let edge = px(EDGE * unit);
    let (x, y) = match side {
        Side::Below => (target.left(), target.bottom() + gap),
        Side::Above => (target.left(), target.top() - gap - card.height),
        Side::Right => (target.right() + gap, target.top()),
    };
    let fit = |at: Pixels, length: Pixels, room: Pixels| at.min(room - length - edge).max(edge);
    let at = point(
        fit(x, card.width, window.width),
        fit(y, card.height, window.height),
    );
    let inside = px(20. * unit);
    let along = match side {
        Side::Right => (target.center().y - at.y).clamp(inside, (card.height - inside).max(inside)),
        // A long row is pointed at near its beginning.
        _ => (target.left() + (target.size.width / 2.).min(px(60. * unit)) - at.x)
            .clamp(inside, card.width - inside),
    };
    let touches = match side {
        Side::Right => at.x >= target.right(),
        Side::Below => at.y >= target.bottom(),
        Side::Above => at.y + card.height <= target.top(),
    };
    Spot {
        at,
        arrow: touches.then_some((side, along)),
    }
}

impl Tour {
    pub(super) fn card(
        &mut self,
        stop: TourStop,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let palette = Palette::of(cx);
        let unit = window.rem_size() / px(16.);
        let room = window.viewport_size();
        let field = self.place(Target::Field);
        let is_typing = stop == TourStop::Search && field.is_some();
        let meant = Target::of(stop).and_then(|it| self.place(it));
        let size = self.place(Target::Card).map(|it| it.size);
        let is_known = size.is_some();
        let size = size.unwrap_or(gpui::size(px(WIDTH * unit), px(190. * unit)));
        let corner = Spot {
            at: point(
                room.width - size.width - px(24. * unit),
                room.height - size.height - px(24. * unit),
            ),
            arrow: None,
        };
        let spot = match (stop, meant) {
            _ if is_typing => corner,
            (TourStop::End, _) if field.is_none() => Spot {
                at: point(
                    (room.width - size.width) / 2.,
                    (room.height - size.height) / 2.,
                ),
                arrow: None,
            },
            (_, Some(meant)) => {
                let side = match stop {
                    TourStop::Unclear => Side::Above,
                    TourStop::Search => Side::Right,
                    _ => Side::Below,
                };
                spot(meant, size, room, side, unit)
            }
            _ => corner,
        };
        let is_lost = meant.is_none() && !is_typing && stop != TourStop::End;
        let words = self.words(stop, is_typing, is_lost, cx);
        let card = div()
            .id("tour-card")
            .role(gpui::Role::Dialog)
            .aria_label(words.0)
            .relative()
            .occlude()
            .w(dp(WIDTH))
            .p(dp(16.))
            .rounded(px(12.))
            .bg(palette.note)
            .text_color(palette.desk_text)
            .type_body()
            .shadow(float_shadow(palette))
            .child(words.1)
            .children(target(Target::Card, cx));
        // Its height is known only after it was drawn once.
        let card = div()
            .absolute()
            .left(spot.at.x)
            .top(spot.at.y)
            .when(!is_known, |card| card.opacity(0.))
            .child(card)
            .children(
                spot.arrow
                    .map(|(side, along)| arrow(side, along, palette.note)),
            );
        let card = self.entrance.show(card, stop as usize, window);
        let ring = meant.filter(|_| !is_typing).map(|meant| {
            let is_on_desk = matches!(stop, TourStop::Search | TourStop::Undo);
            // A row reaches to the edges of its sheet.
            let away = px(if stop == TourStop::Row { -3. } else { 3. } * unit);
            let shadow = if is_on_desk {
                focus_ring(palette.desk_focus, palette.desk)
            } else if stop == TourStop::Row {
                inner_ring(palette.accent)
            } else {
                focus_ring(palette.accent, palette.surface)
            };
            ring(meant.dilate(away), shadow).into_any_element()
        });
        ring.into_iter().chain([card]).collect()
    }

    /// The name for a screen reader, and everything on the card.
    fn words(
        &self,
        stop: TourStop,
        is_typing: bool,
        is_lost: bool,
        cx: &Context<Self>,
    ) -> (String, Div) {
        let palette = Palette::of(cx);
        let (name, key) = match stop {
            TourStop::Row => ("row", "Enter".into()),
            TourStop::Done => ("done", "D".into()),
            TourStop::Undo => ("undo", shortcut("Z")),
            TourStop::Unclear => ("unclear", "N".into()),
            TourStop::Search => ("search", shortcut("K")),
            TourStop::End => ("end", String::new()),
        };
        let say = |part: &str| t!(format!("welcome.tour.{name}.{part}"), keys = shortcut("K"));
        let title = say("title").into_owned();
        let act = |act: fn(&mut Session, &mut Context<Session>)| {
            cx.listener(
                move |this: &mut Self, _: &gpui::ClickEvent, _: &mut Window, cx| {
                    this.session.update(cx, act);
                },
            )
        };
        let body = div()
            .child(div().type_heading().child(title.clone()))
            .child(div().mt(dp(4.)).child(say("text").into_owned()));
        if stop == TourStop::End {
            let body = body.child(
                div()
                    .mt(dp(16.))
                    .flex()
                    .flex_wrap()
                    .gap(dp(8.))
                    .child(
                        Button::new("to-my-mail", t!("welcome.tour.end.go"))
                            .on_desk()
                            .on_click(|_, _, cx| cx.quit()),
                    )
                    .child(
                        Button::new("stay", t!("welcome.tour.end.stay"))
                            .on_desk()
                            .quiet()
                            .on_click(act(Session::end_tour)),
                    ),
            );
            return (title, body);
        }
        let task = if is_typing {
            div().child(say("type").into_owned())
        } else {
            div()
                .flex()
                .items_center()
                .gap(dp(10.))
                .child(
                    div()
                        .flex_none()
                        .px(dp(7.))
                        .rounded(px(5.))
                        .border_1()
                        .border_b_2()
                        .border_color(palette.desk_text.opacity(0.4))
                        .type_note()
                        .child(key),
                )
                .child(div().flex_1().min_w_0().child(say("do").into_owned()))
        };
        let number = stop.number();
        let dots = (1..=TourStop::COUNT).map(|dot| {
            let shade = if dot <= number { 1. } else { 0.27 };
            div()
                .w(dp(if dot == number { 16. } else { 6. }))
                .h(dp(6.))
                .rounded(px(3.))
                .bg(palette.desk_text.opacity(shade))
        });
        let step = t!("welcome.tour.step", step = number, steps = TourStop::COUNT);
        let back = is_lost.then(|| {
            div().mt(dp(12.)).flex().child(
                Button::new("back-to-tour", t!("welcome.tour.back"))
                    .small()
                    .on_desk()
                    .on_click(act(Session::return_to_tour)),
            )
        });
        let leave = div()
            .id("leave-tour")
            .role(gpui::Role::Button)
            .aria_label(t!("welcome.tour.leave").into_owned())
            .tab_index(0)
            .rounded(px(4.))
            .type_note()
            .underline()
            .cursor_pointer()
            .focus_visible(|style| style.shadow(inner_ring(palette.desk_focus)))
            .on_click(act(Session::end_tour))
            .child(t!("welcome.tour.leave").into_owned());
        let body = body
            .child(
                task.mt(dp(12.))
                    .pt(dp(12.))
                    .border_t_1()
                    .border_color(palette.desk_text.opacity(0.14))
                    .font_weight(FontWeight::MEDIUM),
            )
            .children(back)
            .child(
                div()
                    .id("tour-step")
                    .aria_label(step.into_owned())
                    .mt(dp(14.))
                    .flex()
                    .items_center()
                    .gap(dp(5.))
                    .children(dots)
                    .child(div().flex_1())
                    .child(leave),
            );
        (title, body)
    }
}

/// It only shows; the thing below takes the clicks.
fn ring(around: Bounds<Pixels>, shadow: Vec<gpui::BoxShadow>) -> Div {
    div()
        .absolute()
        .left(around.left())
        .top(around.top())
        .w(around.size.width)
        .h(around.size.height)
        .rounded(px(9.))
        .shadow(shadow)
}

fn arrow(side: Side, along: Pixels, color: gpui::Hsla) -> AnyElement {
    let shape = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let (left, top) = (bounds.left(), bounds.top());
            let (right, bottom) = (bounds.right(), bounds.bottom());
            let middle = bounds.center();
            let corners = match side {
                Side::Below => [
                    point(left, bottom),
                    point(middle.x, top),
                    point(right, bottom),
                ],
                Side::Above => [point(left, top), point(middle.x, bottom), point(right, top)],
                Side::Right => [
                    point(right, top),
                    point(left, middle.y),
                    point(right, bottom),
                ],
            };
            let mut path = PathBuilder::fill();
            path.move_to(corners[0]);
            path.line_to(corners[1]);
            path.line_to(corners[2]);
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    );
    let (width, height) = match side {
        Side::Right => (ARROW, ARROW * 2.),
        _ => (ARROW * 2., ARROW),
    };
    let place = div().absolute().w(dp(width)).h(dp(height));
    let half = dp(ARROW);
    match side {
        Side::Below => place.left(along).ml(-half).top(-dp(ARROW)),
        Side::Above => place.left(along).ml(-half).bottom(-dp(ARROW)),
        Side::Right => place.top(along).mt(-half).left(-dp(ARROW)),
    }
    .child(shape.size_full())
    .into_any_element()
}
