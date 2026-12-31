//! Where the card of the tour stands, and what leads from it to its target.

use gpui::{
    AnyElement, Bounds, Div, PathBuilder, Pixels, Point, canvas, div, point, prelude::*, px,
};

use super::card::{ARROW, EDGE};
use crate::shared::ui::dp;

/// On which side of the target the card stands.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Below,
    Above,
    Right,
}

/// The card and its arrow in the window.
pub struct Spot {
    pub at: Point<Pixels>,
    pub arrow: Option<(Side, Pixels)>,
}

/// Beside the target where there is room, and never outside of the window.
pub fn spot(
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

/// It only shows; the thing below takes the clicks.
pub fn ring(around: Bounds<Pixels>, shadow: Vec<gpui::BoxShadow>) -> Div {
    div()
        .absolute()
        .left(around.left())
        .top(around.top())
        .w(around.size.width)
        .h(around.size.height)
        .rounded(px(9.))
        .shadow(shadow)
}

pub fn arrow(side: Side, along: Pixels, color: gpui::Hsla) -> AnyElement {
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
