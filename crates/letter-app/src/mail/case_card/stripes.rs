//! The edge of an airmail envelope.

use gpui::{App, Bounds, Hsla, IntoElement, PathBuilder, Pixels, Point, Styled, canvas, point, px};

use crate::shared::{palette::Palette, ui::dp};

/// Height of one stripe, in pixels.
const STRIPE: f32 = 11.;
/// A round corner is drawn with so many straight lines.
const CORNER: usize = 8;

/// Red, paper, blue, paper, slanted, along the left side of a sheet whose
/// corners have this radius.
pub fn air_mail(radius: Pixels, cx: &App) -> impl IntoElement + use<> {
    let palette = Palette::of(cx);
    let colors = [palette.signal, palette.accent];
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let edge = outline(bounds, radius);
            let mut paint = |shape: Vec<Point<Pixels>>, color: Hsla| {
                let shape = within(shape, &edge);
                if shape.len() < 3 {
                    return;
                }
                let mut path = PathBuilder::fill();
                path.add_polygon(&shape, true);
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            };
            // A quad this narrow has no room for the corners of the sheet.
            let whole = [
                bounds.origin,
                bounds.top_right(),
                bounds.bottom_right(),
                bounds.bottom_left(),
            ];
            paint(whole.to_vec(), palette.raised);
            let count = (f32::from(bounds.size.height) / STRIPE) as usize + 2;
            let slant = bounds.size.width;
            for index in (0..count).step_by(2) {
                let top = bounds.top() + px(index as f32 * STRIPE);
                let stripe = vec![
                    point(bounds.left(), top),
                    point(bounds.right(), top - slant),
                    point(bounds.right(), top - slant + px(STRIPE)),
                    point(bounds.left(), top + px(STRIPE)),
                ];
                paint(stripe, colors[index / 2 % 2]);
            }
        },
    )
    .absolute()
    .left_0()
    .top_0()
    .w(dp(8.))
    .h_full()
}

/// The left end of the sheet, clockwise.
fn outline(bounds: Bounds<Pixels>, radius: Pixels) -> Vec<Point<Pixels>> {
    let round = |middle: Point<Pixels>, from: f32| {
        (0..=CORNER).map(move |step| {
            let angle = from + step as f32 / CORNER as f32 * std::f32::consts::FRAC_PI_2;
            middle + point(radius * angle.cos(), radius * angle.sin())
        })
    };
    let below = point(bounds.left() + radius, bounds.bottom() - radius);
    let above = point(bounds.left() + radius, bounds.top() + radius);
    // The far side may be narrower than the corner, so it lies beyond it.
    let far = bounds.right().max(bounds.left() + radius);
    [point(far, bounds.top()), point(far, bounds.bottom())]
        .into_iter()
        .chain(round(below, std::f32::consts::FRAC_PI_2))
        .chain(round(above, std::f32::consts::PI))
        .collect()
}

/// What of a shape lies inside of another one. Both bulge outwards only.
fn within(shape: Vec<Point<Pixels>>, edge: &[Point<Pixels>]) -> Vec<Point<Pixels>> {
    let ends = edge.iter().cycle().skip(1);
    edge.iter().zip(ends).fold(shape, |shape, (start, end)| {
        let line = *end - *start;
        let depth = |at: Point<Pixels>| {
            let at = at - *start;
            f32::from(line.x) * f32::from(at.y) - f32::from(line.y) * f32::from(at.x)
        };
        let mut kept = Vec::with_capacity(shape.len() + 1);
        for (index, &corner) in shape.iter().enumerate() {
            let next = shape[(index + 1) % shape.len()];
            let (here, there) = (depth(corner), depth(next));
            if here >= 0. {
                kept.push(corner);
            }
            if (here >= 0.) != (there >= 0.) {
                let share = here / (here - there);
                let way = next - corner;
                kept.push(corner + point(way.x * share, way.y * share));
            }
        }
        kept
    })
}

#[cfg(test)]
mod tests {
    use gpui::size;

    use super::*;

    #[test]
    fn stripes_end_where_the_sheet_is_round() {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(8.), px(100.)));
        let edge = outline(bounds, px(10.));
        let stripe = |top: f32| {
            let corners = [(0., top), (8., top - 8.), (8., top + 3.), (0., top + 11.)];
            corners.map(|(x, y)| point(px(x), px(y))).to_vec()
        };
        let far = |at: &Point<Pixels>| (f32::from(at.x) - 10.).hypot(f32::from(at.y) - 10.);
        let first = within(stripe(0.), &edge);
        assert!(first.len() > 2);
        assert!(first.iter().all(|at| at.y >= px(10.) || far(at) < 10.1));
        assert_eq!(within(stripe(44.), &edge).len(), 4, "whole in the middle");
        assert!(within(stripe(-40.), &edge).is_empty());
    }
}
