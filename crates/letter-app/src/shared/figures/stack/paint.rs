//! Paints the pile. Each part has at most five faces, and many found sheets are
//! joined into two, so that a picture stays within its time.

use gpui::{Bounds, Pixels, Point, Window, fill, point, px, size};

use super::{
    super::{
        faces::{Faces, face, shade},
        space::Camera,
        tones::Tones,
    },
    pose::Pose,
    shape::{DEPTH, LENGTH, Shape, Slab, Tab},
};
use crate::shared::palette::mix;

/// Free ground around the pile.
const EDGE: f32 = 16.;
/// How far a found sheet stands out of the block, and further when raised.
const OUT: f32 = 58.;
const RAISED: f32 = 26.;
/// The tops of the sheets are a little lower than the block is high.
const TOP: f32 = 0.925;
/// Shorter blocks are not seen any more.
const FLAT: f32 = 1.;
/// More found sheets are painted as one.
const MOST_OUTLINED: usize = 18;

/// Where a found sheet was painted, to find it under the pointer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    pub tab: usize,
    pub bounds: Bounds<Pixels>,
}

/// Paints the pile and tells where the found sheets are.
pub fn pile(
    shape: &Shape,
    pose: &Pose,
    camera: &Camera,
    tones: &Tones,
    window: &mut Window,
) -> Vec<Target> {
    floor(camera, tones, window);
    let middle = camera.see([0., 0., 0.]).x;
    let aside = |slab: &Slab| {
        let x = camera.see([slab.x + slab.width / 2., 0., 0.]).x;
        (x - middle).abs()
    };
    // From the ends to the middle, where the viewer stands.
    let mut order: Vec<_> = shape.slabs.iter().zip(&pose.slabs).collect();
    order.sort_by(|(a, _), (b, _)| aside(b).as_f32().total_cmp(&aside(a).as_f32()));
    for (slab, share) in order {
        block(slab, slab.height * share, camera, tones, window);
    }
    found(shape, pose, camera, tones, window)
}

fn floor(camera: &Camera, tones: &Tones, window: &mut Window) {
    let (left, right) = (-LENGTH / 2. - EDGE, LENGTH / 2. + EDGE);
    let corners = [
        [left, -3., -EDGE],
        [right, -3., -EDGE],
        [right, -3., DEPTH + EDGE],
        [left, -3., DEPTH + EDGE],
    ];
    face(&corners.map(|spot| camera.see(spot)), tones.floor, window);
}

fn block(slab: &Slab, height: f32, camera: &Camera, tones: &Tones, window: &mut Window) {
    if height < FLAT {
        return;
    }
    let see = |x: f32, y: f32, z: f32| camera.see([x, y, z]);
    let (left, right) = (slab.x, slab.x + slab.width);
    // Only one side is turned to the viewer.
    let side = if see(right, 0., 0.).x < see(right, 0., DEPTH).x {
        right
    } else {
        left
    };
    let low = height * 0.95;
    let corners = [
        see(side, 0., 0.),
        see(side, low, 0.),
        see(side, low, DEPTH),
        see(side, 0., DEPTH),
    ];
    face(&corners, tones.side, window);

    let top = height * TOP;
    let corners = [
        see(left, top, 0.),
        see(right, top, 0.),
        see(right, top, DEPTH),
        see(left, top, DEPTH),
    ];
    let half = mix(tones.paper, tones.paper_shade, 0.6);
    face(&corners, shade(0., tones.paper, half), window);

    let mut lines = Faces::new();
    let hair = point(px(0.8), px(0.));
    for (x, _) in slab.sheets.iter().step_by(4) {
        lines.add_line(see(*x, top, 2.), see(*x, top, DEPTH), hair);
    }
    lines.paint(mix(tones.paper_shade, tones.gap, 0.35), window);

    let mut front = Vec::with_capacity(slab.sheets.len() + 2);
    front.push(see(left, 0., 0.));
    front.extend(
        slab.sheets
            .iter()
            .map(|(x, share)| see(*x, height * share, 0.)),
    );
    front.push(see(right, 0., 0.));
    face(&front, shade(180., tones.paper, tones.paper_shade), window);

    let mut lines = Faces::new();
    for (x, share) in &slab.sheets {
        lines.add_line(see(*x, height * share, 0.), see(*x, 0., 0.), hair);
    }
    lines.paint(tones.gap, window);
}

/// A yellow sheet. It stands for every found mail of its place, and a click on
/// it opens the first of them.
struct Sheet {
    tab: usize,
    at: Tab,
    stands: f32,
    raised: f32,
}

fn sheets(shape: &Shape, pose: &Pose) -> Vec<Sheet> {
    let mut sheets: Vec<Sheet> = Vec::new();
    for (tab, at) in shape.tabs.iter().enumerate() {
        let Some(at) = *at else { continue };
        let (stands, raised) = (pose.tabs[tab], pose.raised[tab]);
        match sheets.iter_mut().find(|sheet| sheet.at == at) {
            Some(sheet) => {
                sheet.stands = sheet.stands.max(stands);
                sheet.raised = sheet.raised.max(raised);
            }
            None => sheets.push(Sheet {
                tab,
                at,
                stands,
                raised,
            }),
        }
    }
    sheets
}

/// The yellow sheets, the outer ones first. Each stands on the ground, but
/// only what looks out of the block is painted.
fn found(
    shape: &Shape,
    pose: &Pose,
    camera: &Camera,
    tones: &Tones,
    window: &mut Window,
) -> Vec<Target> {
    let mut tabs = sheets(shape, pose);
    let aside = |x: f32| (camera.see([x, 0., 0.]).x - camera.see([0., 0., 0.]).x).abs();
    tabs.sort_by(|a, b| aside(b.at.x).as_f32().total_cmp(&aside(a.at.x).as_f32()));

    let is_outlined = tabs.len() <= MOST_OUTLINED;
    let mut faces = Faces::new();
    let (mut targets, mut edges) = (Vec::new(), Faces::new());
    let light = || shade(180., tones.sun, tones.sun_side);
    for Sheet {
        tab,
        at: Tab { x, slab },
        stands,
        raised,
    } in tabs
    {
        let block = &shape.slabs[slab];
        let from = block.height * pose.slabs[slab] * 0.95;
        let to = (block.height + OUT) * stands + RAISED * raised;
        if to <= from {
            continue;
        }
        let corners = [[x, from, 0.], [x, to, 0.], [x, to, DEPTH], [x, from, DEPTH]];
        let corners = corners.map(|spot| camera.see(spot));
        let half = point(px(2.), px(0.));
        let (head, foot) = (corners[1] - half, camera.see([x, 0., 0.]) - half);
        if is_outlined {
            outline(&corners, tones, window);
            face(&corners, light(), window);
            let mut edge = Faces::new();
            edge.add_line(head, foot, half * 2.);
            edge.paint(tones.sun, window);
        } else {
            faces.add(&corners);
            edges.add_line(head, foot, half * 2.);
        }
        targets.push(Target {
            tab,
            bounds: around(&corners),
        });
    }
    faces.paint(light(), window);
    edges.paint(tones.sun, window);
    targets
}

/// Keeps a sheet apart from the one behind it.
fn outline(corners: &[Point<Pixels>; 4], tones: &Tones, window: &mut Window) {
    let [near_low, near_high, far_high, far_low] = *corners;
    let out = |x: f32, y: f32| point(px(x), px(y));
    let side = if far_high.x < near_high.x { -1. } else { 1. };
    let corners = [
        near_low + out(0., 1.),
        near_high + out(0., -1.),
        far_high + out(side, -1.),
        far_low + out(side, 1.),
    ];
    face(&corners, tones.sun_line, window);
}

fn around(corners: &[Point<Pixels>; 4]) -> Bounds<Pixels> {
    let first = Bounds::new(corners[0], size(px(0.), px(0.)));
    corners.iter().fold(first, |bounds, corner| {
        bounds.union(&Bounds::new(*corner, size(px(0.), px(0.))))
    })
}

/// The same numbers as one flat bar, for those who switched motion off.
pub fn bar(
    shape: &Shape,
    pose: &Pose,
    bounds: Bounds<Pixels>,
    tones: &Tones,
    window: &mut Window,
) -> Vec<Target> {
    let scale = bounds.size.width / LENGTH;
    let x = |at: f32| bounds.left() + scale * (at + LENGTH / 2.);
    let band = bounds.size.height * 0.36;
    let top = bounds.bottom() - band;
    for (slab, share) in shape.slabs.iter().zip(&pose.slabs) {
        let part = Bounds::new(point(x(slab.x), top), size(scale * slab.width, band));
        let color = if *share > 0. {
            tones.ordinary
        } else {
            tones.floor
        };
        window.paint_quad(fill(part, color));
    }
    let targets = sheets(shape, pose).into_iter().map(|sheet| {
        let out = band * (0.35 + 0.25 * sheet.raised);
        let place = point(x(sheet.at.x) - px(2.), top - out);
        let bounds = Bounds::new(place, size(px(4.), band + out));
        window.paint_quad(fill(bounds.dilate(px(1.)), tones.sun_line));
        window.paint_quad(fill(bounds, tones.sun));
        let tab = sheet.tab;
        Target { tab, bounds }
    });
    targets.collect()
}
