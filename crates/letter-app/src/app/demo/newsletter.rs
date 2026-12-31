use std::io::Cursor;

use image::{ImageFormat, Rgb, RgbImage};
use letter_html::PictureLoader;
use letter_mail::HtmlBody;
use url::Url;

const TEMPLATE: &str = include_str!("newsletter.html");

/// Designs a text: its first paragraph introduces, each further one is an
/// event with its name on the first line. The button closes it
/// and leads to the site.
pub fn design(subject: &str, body: &str, (button, site): (&str, &str)) -> HtmlBody {
    let mut paragraphs = body.split("\n\n");
    let intro = paragraphs.next().unwrap_or_default();
    let events: String = paragraphs
        .filter_map(|paragraph| paragraph.split_once('\n'))
        .map(|(name, details)| {
            format!(
                "<tr><td class=\"event\" style=\"padding: 12px 36px\">\
                 <h2>{name}</h2><p>{details}</p></td></tr>"
            )
        })
        .collect();
    let markup = TEMPLATE
        .replace("{title}", subject)
        .replace("{intro}", intro)
        .replace("{events}", &events)
        .replace("{button}", button)
        .replace("{site}", site);
    HtmlBody {
        markup,
        images: Vec::new(),
    }
}

/// Draws every remote picture itself, because the demo never goes online.
pub struct Pictures;

impl PictureLoader for Pictures {
    fn load(&self, _: Url, done: letter_html::PictureHandler) {
        let mut file = Cursor::new(Vec::new());
        let drawn = lighthouse().write_to(&mut file, ImageFormat::Png);
        done(drawn.is_ok().then(|| file.into_inner().into()));
    }
}

/// A lighthouse at dusk, twice the size it is shown at.
fn lighthouse() -> RgbImage {
    const WIDTH: u32 = 1200;
    const HEIGHT: u32 = 440;
    const HORIZON: f32 = 330.;
    const TOWER: f32 = 860.;
    const LAMP: f32 = 110.;
    RgbImage::from_fn(WIDTH, HEIGHT, |x, y| {
        let (x, y) = (x as f32, y as f32);
        let from_tower = (x - TOWER).abs();
        let half_width = 16. + (y - LAMP) * 0.07;
        let is_tower = (LAMP - 14.0..HORIZON + 12.).contains(&y) && from_tower < half_width;
        if is_tower {
            let is_lamp = y < LAMP + 14.;
            let is_stripe = ((y - LAMP) / 44.) as u32 % 2 == 1;
            return Rgb(match (is_lamp, is_stripe) {
                (true, _) => [255, 226, 150],
                (false, true) => [186, 62, 56],
                (false, false) => [240, 236, 228],
            });
        }
        if y > HORIZON {
            let depth = (y - HORIZON) / (HEIGHT as f32 - HORIZON);
            return blend([38, 84, 104], [16, 44, 62], depth);
        }
        let sky = blend([28, 58, 92], [244, 164, 118], y / HORIZON);
        // Two beams that fade with the distance from the lamp.
        let is_beam = (y - LAMP).abs() < from_tower * 0.09;
        let glow = if is_beam {
            (0.5 - from_tower / 1300.).max(0.)
        } else {
            0.
        };
        blend(sky.0, [255, 236, 180], glow)
    })
}

fn blend(from: [u8; 3], to: [u8; 3], share: f32) -> Rgb<u8> {
    let mix = |index: usize| {
        let (from, to) = (f32::from(from[index]), f32::from(to[index]));
        (from + (to - from) * share) as u8
    };
    Rgb([mix(0), mix(1), mix(2)])
}
