//! The one camera that figures are seen with.

use gpui::{Pixels, Point, point, px};

/// Right, up, away from the viewer.
pub type Spot = [f32; 3];

const YAW: f32 = -0.1;
const HEIGHT: f32 = 640.;
const DISTANCE: f32 = 1650.;
/// The camera looks at this height.
const AIM: f32 = 50.;
const ZOOM: f32 = 0.885;

/// Looks down on the ground from the front, a little from the side.
#[derive(Debug, Clone, Copy)]
pub struct Camera {
    center: Point<Pixels>,
    /// Pixels for one unit of the picture plane.
    focus: f32,
    /// The middle of the depth of what is looked at.
    depth: f32,
    yaw: (f32, f32),
    pitch: (f32, f32),
}

impl Camera {
    /// `scale` is the number of pixels for one unit at the middle.
    pub fn new(center: Point<Pixels>, scale: f32, depth: f32) -> Self {
        Self {
            center,
            focus: DISTANCE * ZOOM * scale,
            depth: depth / 2.,
            yaw: YAW.sin_cos(),
            pitch: ((HEIGHT - AIM) / DISTANCE).atan().sin_cos(),
        }
    }

    pub fn see(&self, spot: Spot) -> Point<Pixels> {
        let (right, height, distance) = self.turned(spot);
        let scale = self.focus / distance;
        self.center + point(px(right * scale), px(-height * scale))
    }

    /// Pixels for one unit at this place.
    pub fn scale_at(&self, spot: Spot) -> f32 {
        self.focus / self.turned(spot).2
    }

    /// Right, up and away as the camera looks.
    fn turned(&self, [x, y, z]: Spot) -> (f32, f32, f32) {
        let ((yaw_sin, yaw_cos), (sin, cos)) = (self.yaw, self.pitch);
        let z = z - self.depth;
        let right = x * yaw_cos + z * yaw_sin;
        let away = z * yaw_cos - x * yaw_sin + DISTANCE;
        let up = y - HEIGHT;
        let distance = away * cos - up * sin;
        (right, up * cos + away * sin, distance)
    }
}
