//! A pack of sheets that parts: what becomes quiet on one side, what stays in
//! sight on the other.

use gpui::{
    Animation, AnimationExt, AnyElement, App, Bounds, Pixels, Point, Window, canvas, div,
    ease_in_out, point, prelude::*, px,
};

use super::{
    faces::{Faces, face, shade},
    space::Camera,
};
use crate::shared::{
    motion::PARTING,
    palette::{Palette, mix},
};

const MOST_QUIET: usize = 8;
const MOST_KEPT: usize = 3;
/// Half of a sheet, along its short and its long side.
const HALF: (f32, f32) = (74., 98.);
/// The picture is this wide in its own units.
const LENGTH: f32 = 460.;
const DEPTH: f32 = 220.;

/// How a pile of sheets lies.
#[derive(Clone, Copy)]
struct Lie {
    middle: f32,
    turn: f32,
    height: f32,
    gap: f32,
}

const TOGETHER: Lie = Lie {
    middle: 0.,
    turn: 0.3,
    height: 0.,
    gap: 7.,
};
const ASIDE: Lie = Lie {
    middle: -110.,
    turn: 0.42,
    height: 0.,
    gap: 7.,
};
const IN_SIGHT: Lie = Lie {
    middle: 112.,
    turn: 0.3,
    height: 26.,
    gap: 17.,
};

impl Lie {
    fn towards(self, other: Self, share: f32) -> Self {
        let between = |from: f32, to: f32| from + (to - from) * share;
        Self {
            middle: between(self.middle, other.middle),
            turn: between(self.turn, other.turn),
            height: between(self.height, other.height),
            gap: between(self.gap, other.gap),
        }
    }

    /// A spot of a sheet, given in shares of its two sides from its middle.
    fn spot(self, sheet: usize, across: f32, along: f32) -> [f32; 3] {
        let (x, z) = (across * HALF.0, along * HALF.1);
        // No two sheets of a real pack lie quite the same.
        let drift = (sheet * 5 % 3) as f32 * 2.5;
        let (sin, cos) = self.turn.sin_cos();
        [
            self.middle + x * cos + z * sin + drift,
            self.height + self.gap * sheet as f32,
            DEPTH / 2. + z * cos - x * sin,
        ]
    }
}

/// The figure for so many mails on either side. It plays once for each `id`.
pub fn parting(id: usize, quiet: usize, kept: usize, cx: &App) -> AnyElement {
    let sheets = (quiet.min(MOST_QUIET), kept.min(MOST_KEPT));
    let is_calm = cx.reduce_motion() || sheets.0 == 0 || sheets.1 == 0;
    let frame = div().size_full();
    if is_calm {
        return frame.child(drawing(sheets, 1.)).into_any_element();
    }
    let motion = Animation::new(PARTING).with_easing(ease_in_out);
    frame
        .with_animation(("parting", id), motion, move |frame, share| {
            frame.child(drawing(sheets, share))
        })
        .into_any_element()
}

fn drawing(sheets: (usize, usize), share: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, cx| paint(bounds, sheets, share, Palette::of(cx), window),
    )
    .size_full()
}

fn paint(
    bounds: Bounds<Pixels>,
    (quiet, kept): (usize, usize),
    share: f32,
    palette: Palette,
    window: &mut Window,
) {
    let scale = (bounds.size.width / px(LENGTH)).min(bounds.size.height / px(165.));
    let lift = point(px(0.), bounds.size.height * 0.02);
    let camera = Camera::new(bounds.center() + lift, scale, DEPTH);
    let line = mix(palette.quiet, palette.surface, 0.25);
    let paper = (palette.surface, mix(palette.surface, palette.quiet, 0.22));
    let aside = TOGETHER.towards(ASIDE, if kept == 0 { 0. } else { share });
    for sheet in 0..quiet {
        let is_top = sheet + 1 == quiet;
        paint_sheet(&camera, aside, sheet, (paper, line), is_top, window);
    }
    let mut from = TOGETHER;
    from.height = TOGETHER.gap * quiet as f32;
    let in_sight = from.towards(IN_SIGHT, if quiet == 0 { 0. } else { share });
    for sheet in 0..kept {
        let is_top = sheet + 1 == kept;
        let sun = ((palette.sun, palette.sun_side), palette.on_sun);
        paint_sheet(&camera, in_sight, sheet, sun, is_top, window);
    }
}

fn paint_sheet(
    camera: &Camera,
    lie: Lie,
    sheet: usize,
    ((light, dark), line): ((gpui::Hsla, gpui::Hsla), gpui::Hsla),
    is_top: bool,
    window: &mut Window,
) {
    let see = |across: f32, along: f32| camera.see(lie.spot(sheet, across, along));
    let corners = [see(-1., -1.), see(1., -1.), see(1., 1.), see(-1., 1.)];
    face(&corners, shade(200., light, dark), window);
    let mut lines = Faces::new();
    for (corner, from) in corners.iter().enumerate() {
        outline(&mut lines, *from, corners[(corner + 1) % corners.len()]);
    }
    if is_top {
        for (row, end) in [0.35, 0.6, 0.6, 0.45, 0.6, 0.1].into_iter().enumerate() {
            let along = 0.68 - row as f32 * 0.26;
            outline(&mut lines, see(-0.66, along), see(end, along));
        }
    }
    lines.paint(line, window);
}

/// A line of one pixel, whichever way it runs.
fn outline(lines: &mut Faces, from: Point<Pixels>, to: Point<Pixels>) {
    let is_flat = (to.x - from.x).abs() > (to.y - from.y).abs();
    let reach = if is_flat {
        point(px(0.), px(1.))
    } else {
        point(px(1.), px(0.))
    };
    lines.add_line(from, to, reach);
}
