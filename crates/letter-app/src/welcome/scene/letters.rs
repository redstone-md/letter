//! One letter of the heap: where it is while it falls, and how it looks.

use gpui::{Hsla, Pixels, Point, Window, hsla, px};

use super::heap::{HEAP, Kind, Row};
use crate::shared::{
    figures::{Camera, Faces, Spot, face, shade},
    palette::{Palette, mix},
};

/// Half the time from the first letter that starts to the last one.
const SPREAD: f32 = 560.;
/// The letters behind start later than those in front.
const BEHIND: f32 = 420.;
/// Some fall already when the picture opens, or it would open empty.
const EARLY: f32 = 200.;
pub const DROP: f32 = 560.;
const HEIGHT: f32 = 1050.;
const SWAY: f32 = 46.;
/// Letters behind this show no lines: they would be a grey haze.
const FAR: f32 = 160.;
const STAMPS: [u32; 7] = [
    0xb0391f, 0x1f5fb0, 0x6a3fa8, 0x1c7468, 0x8c5a12, 0xa92c6b, 0x44692a,
];

pub struct Tones {
    pub haze: Hsla,
    pub shade: Hsla,
    pub edge: Hsla,
    pub crease: Hsla,
    pub print: Hsla,
    pub papers: [Hsla; 5],
}

impl Tones {
    pub fn of(palette: &Palette) -> Self {
        let (paper, muted, desk) = (palette.desk_text, palette.desk_muted, palette.desk);
        let white = gpui::white();
        Self {
            haze: mix(desk, palette.compose, 0.3),
            shade: mix(muted, desk, 0.42),
            edge: mix(muted, desk, 0.55),
            crease: mix(muted, desk, 0.25),
            print: mix(muted, desk, 0.12),
            papers: [
                paper,
                mix(paper, muted, 0.3),
                white,
                mix(paper, muted, 0.62),
                mix(paper, white, 0.5),
            ],
        }
    }
}

pub fn part(ms: f32, from: f32, to: f32) -> f32 {
    ((ms - from) / (to - from)).clamp(0., 1.)
}

pub fn stamp(index: usize) -> Hsla {
    let color = STAMPS.get(index % STAMPS.len()).copied();
    color.map_or(hsla(0., 0., 0., 1.), |color| gpui::rgb(color).into())
}

fn add(a: Spot, b: Spot, share: f32) -> Spot {
    [
        a[0] + b[0] * share,
        a[1] + b[1] * share,
        a[2] + b[2] * share,
    ]
}

fn dot(a: Spot, b: Spot) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Spot, b: Spot) -> Spot {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: Spot) -> Spot {
    let length = dot(a, a).sqrt().max(f32::EPSILON);
    a.map(|part| part / length)
}

fn turned(v: Spot, axis: Spot, angle: f32) -> Spot {
    let (sin, cos) = angle.sin_cos();
    let straight = add(v.map(|part| part * cos), cross(axis, v), sin);
    add(straight, axis, dot(axis, v) * (1. - cos))
}

/// The same number for the same letter every time, between 0 and 1.
fn scatter(index: usize, salt: f64) -> f32 {
    let wave = (index as f64 * 127.1 + salt * 311.7).sin() * 43758.5453;
    (wave - wave.floor()) as f32
}

pub struct Letter {
    pub at: Spot,
    u: Spot,
    v: Spot,
    kind: Kind,
    look: usize,
}

/// The heap at a moment, those behind first. Letters that did not start yet are
/// missing.
pub fn heap(ms: f32) -> Vec<Letter> {
    let rows = HEAP.iter().enumerate();
    let mut letters: Vec<_> = rows
        .filter_map(|(index, row)| pose(row, index, ms))
        .collect();
    letters.sort_by(|a, b| (b.at[2].total_cmp(&a.at[2])).then(a.at[1].total_cmp(&b.at[1])));
    letters
}

fn pose(&(at, u, v, width, height, kind, look): &Row, index: usize, ms: f32) -> Option<Letter> {
    let start = SPREAD * scatter(index, 1.) - EARLY + (420. - at[2]) / 840. * BEHIND;
    let p = part(ms, start, start + DROP);
    if p <= 0. {
        return None;
    }
    let half = |side: Spot, length: f32| side.map(|part| part * length / 2.);
    let (at, u, v) = if p < 1. {
        let left = 1. - p.powf(1.5);
        let axis = unit([
            scatter(index, 4.) - 0.5,
            (scatter(index, 5.) - 0.5) * 0.5,
            scatter(index, 6.) - 0.5,
        ]);
        let spin = (scatter(index, 2.) - 0.5) * 3.6 * (1. - p).powi(3);
        let sway = (p * 5. + index as f32).sin() * SWAY * (1. - p);
        let from = (scatter(index, 3.) - 0.5) * 260.;
        let away = [sway + from * left, HEIGHT * left, -40. * left];
        let turn = |side| turned(side, axis, spin);
        (add(at, away, 1.), turn(u), turn(v))
    } else {
        (at, u, v)
    };
    Some(Letter {
        at,
        u: half(u, width),
        v: half(v, height),
        kind,
        look,
    })
}

pub type Line = (Point<Pixels>, Point<Pixels>);

/// Lines of one colour in one path.
pub fn lines(lines: &[Line], width: f32, color: Hsla, window: &mut Window) {
    let mut faces = Faces::new();
    for &(from, to) in lines {
        let way = to - from;
        let length = way.magnitude().max(1.) as f32;
        let side = gpui::point(px(-way.y.as_f32()), px(way.x.as_f32())) * (width / length);
        faces.add_line(from - side * 0.5, to - side * 0.5, side);
    }
    faces.paint(color, window);
}

impl Letter {
    /// `dim` is how far it sank into the haze.
    pub fn paint(&self, camera: &Camera, tones: &Tones, dim: f32, window: &mut Window) {
        let see = |a: f32, b: f32| camera.see(add(add(self.at, self.u, a), self.v, b));
        let corners = [see(-1., -1.), see(1., -1.), see(1., 1.), see(-1., 1.)];
        let facing = unit(cross(self.v, self.u));
        let up = if facing[1] < 0. {
            facing.map(|part| -part)
        } else {
            facing
        };
        let lit = (dot(up, unit([-0.45, 0.8, -0.4])) * 0.6 + 0.42).clamp(0., 1.);
        let fade = |color| mix(color, tones.haze, dim);
        let paper = tones.papers[self.look % tones.papers.len()];
        let light = mix(tones.shade, paper, (lit + 0.12).clamp(0., 1.));
        let dark = mix(tones.shade, paper, (lit - 0.2).clamp(0., 1.));
        let scale = camera.scale_at(self.at);
        // How thick the paper is shows at the edge that is lowest on screen.
        let thick = (2.7 * scale).max(1.);
        let mut low = corners;
        low.sort_by(|a, b| b.y.partial_cmp(&a.y).unwrap_or(std::cmp::Ordering::Equal));
        let down = gpui::point(px(0.), px(thick / 2.));
        let edge = [(low[0] + down, low[1] + down)];
        lines(&edge, thick * 1.6, fade(tones.edge), window);
        face(&corners, shade(200., fade(light), fade(dark)), window);
        let is_near = self.at[2] < FAR;
        if self.kind == Kind::Sheet {
            if is_near {
                let text = [0., 1., 2., 3.].map(|row| {
                    let end = if row == 2. { 0.1 } else { 0.68 };
                    (see(-0.7, 0.66 - row * 0.36), see(end, 0.66 - row * 0.36))
                });
                lines(&text, 1.3 * scale, fade(tones.print), window);
            }
            return;
        }
        // The corners run against the clock where the front is seen.
        let sum: f32 = (0..4)
            .map(|index| {
                let (a, b) = (corners[index], corners[(index + 1) % 4]);
                a.x.as_f32() * b.y.as_f32() - b.x.as_f32() * a.y.as_f32()
            })
            .sum();
        if (self.kind == Kind::Front) == (sum < 0.) {
            let place = [
                see(0.62, 0.28),
                see(0.88, 0.28),
                see(0.88, 0.8),
                see(0.62, 0.8),
            ];
            face(&place, fade(stamp(self.look)), window);
            if is_near {
                let address = [
                    (see(-0.3, -0.12), see(0.42, -0.12)),
                    (see(-0.3, -0.42), see(0.16, -0.42)),
                ];
                lines(&address, 1.4 * scale, fade(tones.print), window);
            }
        } else {
            let top = if self.look % 2 == 1 { 1. } else { -1. };
            let flap = [see(-1., top), see(0., -top * 0.12), see(1., top)];
            let (light, dark) = (mix(light, tones.shade, 0.1), mix(dark, tones.shade, 0.22));
            face(&flap, shade(200., fade(light), fade(dark)), window);
            let creases = [(flap[0], flap[1]), (flap[1], flap[2])];
            lines(&creases, 1.2 * scale, fade(tones.crease), window);
        }
    }
}
