//! Where the pile stands in the space it was given.

use gpui::{Bounds, Pixels, point};

use super::{
    super::{level::Level, space::Camera},
    labels::{self, Part},
    shape::{DEPTH, LENGTH, Shape},
};

/// In a lower room, in `dp`, the block would be a line. A flat bar is clearer.
const ROOM: f32 = 64.;

/// The room for the pile, above the labels.
pub struct Stage {
    pub bounds: Bounds<Pixels>,
    pub camera: Camera,
    pub is_flat: bool,
}

impl Stage {
    pub fn new(bounds: Bounds<Pixels>, unit: Pixels, level: Level) -> Self {
        let height = (bounds.size.height - unit * labels::HEIGHT).max(unit);
        let width = bounds.size.width;
        // The pile fills the width, unless it would grow out of its room.
        let scale = f32::min(width / unit / 1192., height / unit / 240.).min(1.35);
        let center = point(bounds.left() + width * 0.5, bounds.top() + height * 0.7);
        Self {
            bounds: Bounds::new(bounds.origin, gpui::size(width, height)),
            camera: Camera::new(center, scale * unit.as_f32(), DEPTH),
            is_flat: level.is_flat() || height < unit * ROOM,
        }
    }

    pub fn parts(&self, shape: &Shape) -> Vec<Part> {
        let foot = |x: f32| {
            if self.is_flat {
                let share = x / LENGTH + 0.5;
                let width = self.bounds.size.width;
                point(self.bounds.left() + width * share, self.bounds.bottom())
            } else {
                self.camera.see([x, 0., 0.])
            }
        };
        let slabs = shape.slabs.iter();
        slabs
            .map(|slab| Part {
                ends: (foot(slab.x).x, foot(slab.x + slab.width).x),
                middle: foot(slab.x + slab.width / 2.),
            })
            .collect()
    }
}
