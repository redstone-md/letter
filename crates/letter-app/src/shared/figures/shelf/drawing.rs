//! Paints the shelf with quads. Only what needs the user has a side face,
//! which is a path.

use std::{cell::RefCell, rc::Rc, time::Instant};

use chrono::{DateTime, TimeDelta, Utc};
use gpui::{
    App, Bounds, Hsla, IntoElement, Pixels, Styled, Window, canvas, fill, outline, point, px, size,
};
use letter_core::Place;
use letter_mail::Arrival;

use super::{
    super::{
        faces::{Faces, face, shade},
        level::Level,
        tones::Tones,
    },
    axis,
    motion::ShelfMotion,
    plan::{ShelfPlan, Span, stands_alone},
};
use crate::shared::palette::Palette;

/// Room below the sheets for the hours.
const AXIS: f32 = 19.;
/// How far a sheet rises under the pointer.
const RISE: f32 = 8.;
/// More side faces than these are joined and lose their light.
const SIDES_WITH_LIGHT: usize = 24;
/// An outline needs so much room; thinner sheets are filled.
const OUTLINED: f32 = 4.;

/// The right end is now. It may lag so far behind until something is painted.
const STALE: TimeDelta = TimeDelta::minutes(10);

/// All that a picture of the shelf is made of.
pub struct Shelf {
    pub mails: Rc<[Arrival]>,
    pub since: DateTime<Utc>,
    pub motion: Rc<RefCell<ShelfMotion>>,
    pub place: Rc<RefCell<ShelfPlace>>,
    pub level: Level,
}

/// Where the shelf was painted last, to find the sheet under the pointer.
#[derive(Default)]
pub struct ShelfPlace {
    pub plan: ShelfPlan,
    pub bounds: Bounds<Pixels>,
    unit: Pixels,
    until: DateTime<Utc>,
    mails: Option<Rc<[Arrival]>>,
    hours: Vec<(f32, DateTime<Utc>)>,
}

impl ShelfPlace {
    /// The sheet at a point of the window.
    pub fn hit(&self, at: gpui::Point<Pixels>) -> Option<usize> {
        if self.unit <= px(0.) || !self.bounds.contains(&at) {
            return None;
        }
        self.plan.hit((at.x - self.bounds.left()) / self.unit)
    }

    /// The middle of a sheet, from the left end of the shelf.
    pub fn middle(&self, mark: usize) -> Pixels {
        self.unit * (self.plan.x(mark) + 2.)
    }

    /// Plans anew only for other mail or another width.
    fn fit(&mut self, shelf: &Shelf, bounds: Bounds<Pixels>, unit: Pixels) {
        let now = Utc::now();
        let is_same = self
            .mails
            .as_ref()
            .is_some_and(|mails| Rc::ptr_eq(mails, &shelf.mails))
            && self.bounds.size == bounds.size
            && self.unit == unit
            && now - self.until < STALE;
        self.bounds = bounds;
        if is_same {
            return;
        }
        let width = bounds.size.width / unit;
        self.unit = unit;
        self.mails = Some(shelf.mails.clone());
        self.until = now;
        let span = Span {
            since: shelf.since,
            until: now,
            width,
        };
        self.plan = ShelfPlan::new(&shelf.mails, span);
        self.hours = axis::hours(&self.plan, &shelf.mails, span);
    }
}

/// Measures of one picture, in pixels.
pub(super) struct Frame {
    pub left: Pixels,
    pub right: Pixels,
    pub top: Pixels,
    /// What the sheets stand on.
    pub base: Pixels,
    /// One `dp`.
    pub unit: Pixels,
    pub tones: Tones,
    desk: Hsla,
}

pub fn shelf_drawing(shelf: Shelf) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            let unit = window.rem_size() / 16.;
            shelf.place.borrow_mut().fit(&shelf, bounds, unit);
            shelf
        },
        |bounds, shelf, window, cx| {
            let started = Instant::now();
            shelf.paint(bounds, window, cx);
            Level::note(started.elapsed(), cx);
        },
    )
    .size_full()
}

/// A sheet ready to be painted.
struct Sheet {
    place: Place,
    x: Pixels,
    width: Pixels,
    height: Pixels,
    lift: Pixels,
}

impl Shelf {
    fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let palette = Palette::of(cx);
        let place = self.place.borrow();
        let unit = place.unit;
        let frame = Frame {
            left: bounds.left(),
            right: bounds.right(),
            top: bounds.top(),
            base: bounds.bottom() - unit * AXIS,
            unit,
            tones: Tones::of(&palette),
            desk: palette.desk_end,
        };
        let ground = Bounds::new(
            point(frame.left, frame.base),
            size(bounds.size.width, px(1.)),
        );
        window.paint_quad(fill(ground, frame.tones.muted.opacity(0.35)));
        axis::paint(&frame, &place.hours, place.plan.most, window, cx);

        let sheets = self.sheets(&place.plan, &frame);
        if !self.level.is_flat() {
            sides(&sheets, &frame, window);
        }
        for sheet in &sheets {
            sheet.paint(&frame, place.plan.step, window);
        }
    }

    fn sheets(&self, plan: &ShelfPlan, frame: &Frame) -> Vec<Sheet> {
        let motion = self.motion.borrow();
        let mut lifts = vec![0.; plan.marks.len()];
        for (mail, lift) in motion.lifted() {
            // Ids grow with the arrival, so the mails are sorted by them.
            let index = self.mails.partition_point(|other| other.id < mail);
            let is_here = self.mails.get(index).is_some_and(|other| other.id == mail);
            if let Some(mark) = plan.mark_of(index).filter(|_| is_here) {
                lifts[mark] = f32::max(lifts[mark], lift);
            }
        }
        let sheets = plan.marks.iter().zip(lifts).enumerate();
        let sheets = sheets.map(|(index, (mark, lift))| {
            let widest = match mark.place {
                Place::NeedsMe => 4.,
                Place::Quiet | Place::Spam => 2.5,
                _ => 3.,
            };
            let mail = self.mails[mark.mails.start].id;
            Sheet {
                place: mark.place,
                x: frame.left + frame.unit * plan.x(index),
                width: frame.unit * f32::min(widest, plan.step - 0.8).max(1.),
                height: frame.unit * motion.height(mail, mark.place),
                lift: frame.unit * RISE * lift,
            }
        });
        sheets.collect()
    }
}

impl Sheet {
    fn paint(&self, frame: &Frame, step: f32, window: &mut Window) {
        let tones = frame.tones;
        let top = frame.base - self.lift - self.height;
        let bounds = Bounds::new(point(self.x, top), size(self.width, self.height));
        let is_wide = step >= OUTLINED;
        match self.place {
            Place::NeedsMe => {
                if is_wide {
                    // Keeps one yellow sheet apart from the next.
                    window.paint_quad(fill(bounds.dilate(px(1.)), frame.desk));
                }
                window.paint_quad(fill(bounds, tones.sun));
            }
            Place::Unclear => {
                // Broken, like the edge of an unclear mail in a list.
                let gap = self.height * 0.09;
                let part = (self.height - gap * 2.) / 3.;
                for number in 0..3 {
                    let y = top + (part + gap) * number as f32;
                    let dash = Bounds::new(point(self.x, y), size(self.width, part));
                    window.paint_quad(fill(dash, tones.text));
                }
            }
            Place::Later | Place::Spam => {
                let color = if self.place == Place::Later {
                    tones.ordinary
                } else {
                    tones.aside
                };
                if is_wide {
                    let bounds = Bounds::new(
                        bounds.origin,
                        size(bounds.size.width + frame.unit, bounds.size.height),
                    );
                    window.paint_quad(outline(bounds, color, gpui::BorderStyle::Solid));
                } else {
                    window.paint_quad(fill(bounds, color.opacity(0.6)));
                }
            }
            Place::Ordinary => window.paint_quad(fill(bounds, tones.ordinary)),
            Place::Quiet => window.paint_quad(fill(bounds, tones.aside)),
        }
    }

    /// The side that is turned away from the light.
    fn side(&self, frame: &Frame) -> [gpui::Point<Pixels>; 4] {
        let (deep, rise) = if self.place == Place::NeedsMe {
            (10., 6.)
        } else {
            (7., 4.)
        };
        // A sunk sheet is seen from farther away.
        let share = (self.height / (frame.unit * 54.) + 0.2).min(1.);
        let reach = point(frame.unit * deep * share, -(frame.unit * rise * share));
        let foot = point(self.x + self.width, frame.base - self.lift);
        let head = point(foot.x, foot.y - self.height);
        [foot, head, head + reach, foot + reach]
    }
}

fn sides(sheets: &[Sheet], frame: &Frame, window: &mut Window) {
    let tones = frame.tones;
    let standing = || sheets.iter().filter(|sheet| stands_alone(sheet.place));
    if standing().count() <= SIDES_WITH_LIGHT {
        for sheet in standing() {
            let (from, to) = if sheet.place == Place::NeedsMe {
                (tones.sun_side, tones.sun)
            } else {
                (tones.side, tones.side_light)
            };
            face(&sheet.side(frame), shade(90., from, to), window);
        }
        return;
    }
    for (place, color) in [
        (Place::Unclear, tones.side),
        (Place::NeedsMe, tones.sun_side),
    ] {
        let mut faces = Faces::new();
        for sheet in standing().filter(|sheet| sheet.place == place) {
            faces.add(&sheet.side(frame));
        }
        faces.paint(color, window);
    }
}
