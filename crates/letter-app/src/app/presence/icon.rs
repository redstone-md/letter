//! The envelope beside the clock, drawn here because it has several states and
//! every desktop scales it from one size.

/// Pixels on each side.
pub(super) const SIZE: u32 = 32;
/// Points looked at in each pixel and direction, which makes edges smooth.
const FINENESS: u32 = 4;

const PAPER: [f32; 3] = [255., 255., 255.];
const BLUE: [f32; 3] = [31., 95., 174.];
const SUN: [f32; 3] = [255., 198., 41.];
const EDGE: [f32; 3] = [122., 84., 0.];
const RED: [f32; 3] = [196., 43., 28.];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Envelope {
    /// Something waits for the user.
    pub has_dot: bool,
    /// An account is not read.
    pub is_struck: bool,
}

impl Envelope {
    /// RGBA, row by row.
    pub fn pixels(self) -> Vec<u8> {
        let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
        for y in 0..SIZE {
            for x in 0..SIZE {
                pixels.extend(self.pixel(x, y));
            }
        }
        pixels
    }

    fn pixel(self, x: u32, y: u32) -> [u8; 4] {
        let mut sum = [0f32; 3];
        let mut hits = 0f32;
        for step in 0..FINENESS * FINENESS {
            let shift = |step: u32| (step as f32 + 0.5) / FINENESS as f32;
            let point = (
                x as f32 + shift(step % FINENESS),
                y as f32 + shift(step / FINENESS),
            );
            if let Some(color) = self.color_at(point) {
                hits += 1.;
                for (sum, part) in sum.iter_mut().zip(color) {
                    *sum += part;
                }
            }
        }
        let [red, green, blue] = sum.map(|part| (part / hits.max(1.)) as u8);
        let cover = hits / (FINENESS * FINENESS) as f32;
        [red, green, blue, (cover * 255.) as u8]
    }

    fn color_at(self, point: (f32, f32)) -> Option<[f32; 3]> {
        if self.has_dot {
            let distance = (point.0 - 24.5).hypot(point.1 - 7.5);
            if distance < 6. {
                return Some(SUN);
            } else if distance < 7.4 {
                return Some(EDGE);
            }
        }
        if self.is_struck {
            let distance = from_line(point, (4., 28.5), (27., 5.5));
            if distance < 1.7 {
                return Some(RED);
            } else if distance < 3. {
                return Some(PAPER);
            }
        }
        // How far inside the round corners of the envelope.
        let reach = |at: f32, middle: f32, half: f32| (at - middle).abs() - (half - 3.);
        let (across, down) = (reach(point.0, 16., 15.), reach(point.1, 17.5, 11.));
        let outside = across.max(0.).hypot(down.max(0.)) - 3. + across.max(down).min(0.);
        let is_flap = from_line(point, (2., 9.), (16., 19.)) < 1.2
            || from_line(point, (30., 9.), (16., 19.)) < 1.2;
        match outside {
            distance if distance > 0. => None,
            distance if distance > -2.2 || is_flap => Some(BLUE),
            _ => Some(PAPER),
        }
    }
}

fn from_line(point: (f32, f32), start: (f32, f32), end: (f32, f32)) -> f32 {
    let (along, up) = (end.0 - start.0, end.1 - start.1);
    let (x, y) = (point.0 - start.0, point.1 - start.1);
    let part = ((x * along + y * up) / (along * along + up * up)).clamp(0., 1.);
    (x - along * part).hypot(y - up * part)
}
