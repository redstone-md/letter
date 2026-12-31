//! The three letters that rise from the heap, and the ribbons that lead from
//! them to their lines.

use gpui::{Hsla, Pixels, Point, Window, point, px};

use super::letters::{lines, part, stamp};
use crate::shared::{
    figures::{Camera, face, shade},
    palette::{Palette, mix},
};

pub const RISE: (f32, f32) = (1720., 520.);
pub const RISE_STEP: f32 = 90.;
pub const RIBBON: (f32, f32) = (2180., 2760.);
pub const RIBBON_STEP: f32 = 110.;

const PIECES: usize = 26;
/// The ribbon first goes this much higher than its flag, so that it seems to
/// have some weight.
const LIFT: f32 = 24.;

struct Look {
    at: [f32; 3],
    size: (f32, f32),
    turn: f32,
    lean: f32,
    stamp: usize,
}

const CHOSEN: [Look; 3] = [
    Look {
        at: [-236., 14., 40.],
        size: (156., 92.),
        turn: -0.16,
        lean: 0.09,
        stamp: 0,
    },
    Look {
        at: [-84., 34., -6.],
        size: (148., 88.),
        turn: -0.03,
        lean: -0.05,
        stamp: 2,
    },
    Look {
        at: [62., 6., 44.],
        size: (146., 86.),
        turn: 0.12,
        lean: 0.06,
        stamp: 3,
    },
];

pub struct Tones {
    edge: Hsla,
    crease: Hsla,
    print: Hsla,
    white: Hsla,
    shaded: Hsla,
    flap: Hsla,
    flap_top: Hsla,
    inside: Hsla,
    name: Hsla,
    sun: Hsla,
    sun_low: Hsla,
    sun_side: Hsla,
}

impl Tones {
    pub fn of(palette: &Palette) -> Self {
        let (paper, muted, desk) = (palette.desk_text, palette.desk_muted, palette.desk);
        Self {
            edge: mix(muted, desk, 0.55),
            crease: mix(muted, desk, 0.25),
            print: mix(muted, desk, 0.12),
            white: gpui::white(),
            shaded: mix(gpui::white(), muted, 0.28),
            flap: mix(paper, muted, 0.75),
            flap_top: mix(paper, muted, 0.35),
            inside: mix(muted, desk, 0.5),
            name: palette.on_sun,
            sun: palette.sun,
            sun_low: mix(palette.sun, palette.sun_side, 0.8),
            sun_side: palette.sun_side,
        }
    }
}

/// An open envelope that stands up and faces the reader.
pub struct Chosen {
    look: &'static Look,
    /// From 0 to 1, and a little further on the way.
    up: f32,
    spot: [f32; 3],
}

/// `lift` moves all three, when the heap leaves.
pub fn chosen(ms: f32, lift: f32) -> [Chosen; 3] {
    std::array::from_fn(|index| {
        let look = &CHOSEN[index];
        let from = RISE.0 + index as f32 * RISE_STEP;
        let p = part(ms, from, from + RISE.1);
        let up = if p <= 0. {
            0.
        } else {
            1. - (1. - p).powi(3) * (p * 4.2).cos()
        };
        let [x, y, z] = look.at;
        let spot = [x, y + 34. - lift + (up - 1.) * 200., z];
        Chosen { look, up, spot }
    })
}

impl Chosen {
    fn see(&self, camera: &Camera, a: f32, b: f32) -> Point<Pixels> {
        let ([x, y, z], (width, height)) = (self.spot, self.look.size);
        let ((sin, cos), lean) = (self.look.turn.sin_cos(), self.look.lean);
        let half = width / 2.;
        camera.see([
            x + (a * cos - b * lean) * half,
            y + height * b + a * lean * half,
            z + a * sin * half + b * 10.,
        ])
    }

    /// Its flap and what is inside, behind the ribbon.
    pub fn paint_back(&self, camera: &Camera, tones: &Tones, window: &mut Window) {
        if self.up <= 0. {
            return;
        }
        let see = |a, b| self.see(camera, a, b);
        let open = part(self.up, 0.5, 1.);
        let flap = [see(-1., 1.), see(0., 1. + 0.62 * open), see(1., 1.)];
        face(&flap, shade(180., tones.flap_top, tones.flap), window);
        let inside = [see(-1., 1.), see(1., 1.), see(1., 0.5), see(-1., 0.5)];
        face(&inside, tones.inside, window);
    }

    pub fn paint_front(&self, camera: &Camera, tones: &Tones, window: &mut Window) {
        if self.up <= 0. {
            return;
        }
        let see = |a, b| self.see(camera, a, b);
        let scale = camera.scale_at(self.spot);
        let (left, fold, right) = (see(-1., 1.), see(0., 0.62), see(1., 1.));
        let (low_left, low_right) = (see(-1., 0.), see(1., 0.));
        lines(&[(low_left, low_right)], 3. * scale, tones.edge, window);
        let paper = shade(190., tones.white, tones.shaded);
        face(&[low_left, low_right, right, fold, left], paper, window);
        lines(
            &[(left, fold), (fold, right)],
            1.4 * scale,
            tones.crease,
            window,
        );
        let place = [
            see(0.6, 0.16),
            see(0.84, 0.16),
            see(0.84, 0.6),
            see(0.6, 0.6),
        ];
        face(&place, stamp(self.look.stamp), window);
        let name = [(see(-0.8, 0.42), see(-0.16, 0.42))];
        lines(&name, 2.6 * scale, tones.name, window);
        let street = [(see(-0.8, 0.22), see(-0.36, 0.22))];
        lines(&street, 1.8 * scale, tones.print, window);
    }

    /// Where its ribbon begins, and how wide the ribbon is there.
    pub fn mouth(&self, camera: &Camera) -> (Point<Pixels>, Pixels) {
        let [x, y, z] = self.spot;
        let y = y + self.look.size.1 * 0.8;
        let left = camera.see([x - 22., y, z + 4.]);
        let right = camera.see([x + 22., y, z + 4.]);
        (point((left.x + right.x) / 2., left.y), right.x - left.x)
    }
}

/// How much of a ribbon is there.
pub fn ribbon_share(ms: f32, index: usize) -> f32 {
    let later = index as f32 * RIBBON_STEP;
    in_out(part(ms, RIBBON.0 + later, RIBBON.1 + later))
}

pub fn in_out(t: f32) -> f32 {
    if t < 0.5 {
        4. * t * t * t
    } else {
        1. - (2. - 2. * t).powi(3) / 2.
    }
}

/// Up out of the letter, then to the line.
fn way(from: Point<Pixels>, to: Point<Pixels>, lift: Pixels, s: f32) -> Point<Pixels> {
    let across = to.x - from.x;
    let first = point(from.x + across * 0.02, to.y + lift);
    let second = point(from.x + across * 0.18, to.y);
    let q = 1. - s;
    from * (q * q * q) + first * (3. * q * q * s) + second * (3. * q * s * s) + to * (s * s * s)
}

/// `unit` is one dp in pixels.
pub fn paint_ribbon(
    (from, width): (Point<Pixels>, Pixels),
    (to, height): (Point<Pixels>, Pixels),
    (share, unit): (f32, f32),
    tones: &Tones,
    window: &mut Window,
) {
    if share <= 0. {
        return;
    }
    let lift = px(LIFT * unit);
    let (mut left, mut right, mut under) = (Vec::new(), Vec::new(), Vec::new());
    for piece in 0..=PIECES {
        let s = share * piece as f32 / PIECES as f32;
        let at = way(from, to, lift, s);
        let ahead = way(from, to, lift, (s + 0.004).min(1.));
        let behind = way(from, to, lift, (s - 0.004).max(0.));
        let along = ahead - behind;
        let length = (along.magnitude() as f32).max(f32::EPSILON);
        let half = (width + (height - width) * s).as_f32() / 2.;
        let side = point(px(-along.y.as_f32()), px(along.x.as_f32())) * (half / length);
        left.push(at + side);
        right.push(at - side);
        // The lower edge ends where the flat flag begins.
        let drop = ((to.x - at.x) / px(40. * unit)).clamp(0., 1.) * unit;
        under.push(at + side + point(px(2.5 * drop), px(5. * drop)));
    }
    let closed = |mut side: Vec<Point<Pixels>>| {
        side.reverse();
        [left.clone(), side].concat()
    };
    face(&closed(under), tones.sun_side, window);
    face(&closed(right), shade(0., tones.sun_low, tones.sun), window);
}
