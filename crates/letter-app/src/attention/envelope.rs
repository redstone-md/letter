use gpui::{
    App, BoxShadow, Hsla, IntoElement, PathBuilder, Pixels, Window, canvas, div, linear_color_stop,
    linear_gradient, point, prelude::*, px,
};

use crate::shared::{palette::Palette, ui::dp};

const WIDTH: f32 = 116.;
const HEIGHT: f32 = 78.;

/// A closed envelope at rest: nothing is waiting in it.
pub fn closed_envelope(cx: &App) -> impl IntoElement + use<> {
    let palette = Palette::of(cx);
    let folds = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let at = |x: f32, y: f32| {
                bounds.origin + point(bounds.size.width * x, bounds.size.height * y)
            };
            let line = |points: [gpui::Point<Pixels>; 3], width: f32, window: &mut Window| {
                stroke(points, px(width), palette.bar, window);
            };
            line([at(0., 1.), at(0.5, 0.46), at(1., 1.)], 1., window);
            line([at(0., 0.), at(0.5, 0.58), at(1., 0.)], 1.5, window);
        },
    );
    div()
        .flex_none()
        .w(dp(WIDTH))
        .h(dp(HEIGHT))
        .rounded(px(3.))
        .border_1()
        .border_color(palette.bar)
        .bg(linear_gradient(
            160.,
            linear_color_stop(palette.raised, 0.),
            linear_color_stop(palette.selected, 1.),
        ))
        .shadow(vec![BoxShadow {
            color: palette.shadow.opacity(0.16),
            offset: point(px(0.), px(10.)),
            blur_radius: px(18.),
            spread_radius: px(-6.),
            inset: false,
        }])
        .child(folds.size_full())
}

fn stroke(points: [gpui::Point<Pixels>; 3], width: Pixels, color: Hsla, window: &mut Window) {
    let [from, middle, to] = points;
    let mut path = PathBuilder::stroke(width);
    path.move_to(from);
    path.line_to(middle);
    path.line_to(to);
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}
