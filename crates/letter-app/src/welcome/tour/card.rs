//! The card of a stop, its arrow and the ring around what is meant.

use gpui::{AnyElement, Context, Div, FontWeight, Window, div, point, prelude::*, px};
use rust_i18n::t;

use super::{
    Target, Tour,
    spot::{Side, Spot, arrow, ring, spot},
    target,
};
use crate::{
    session::{Session, TourStop},
    shared::{
        keys::shortcut,
        palette::Palette,
        ui::{Button, TypeScale, dp, float_shadow, focus_ring, inner_ring},
    },
};

const WIDTH: f32 = 324.;
pub const ARROW: f32 = 6.;
/// To the edges of the window.
pub const EDGE: f32 = 8.;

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
