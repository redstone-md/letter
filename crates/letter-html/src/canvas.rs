use anyrender::{AntiAliasing, ImageRenderer, PaintScene};
use anyrender_vello_cpu::VelloCpuImageRenderer;
use blitz_dom::{BaseDocument, Point, util::Color};
use blitz_paint::paint_scene;
use kurbo::{Affine, Rect};
use peniko::Fill;

use crate::page::{Page, Tile};

/// Draws strips of a document. Keeps its buffers between strips.
#[derive(Default)]
pub(crate) struct Canvas {
    renderer: Option<(u32, u32, VelloCpuImageRenderer)>,
}

impl Canvas {
    pub fn draw(
        &mut self,
        document: &mut BaseDocument,
        index: usize,
        page: (u32, u32),
        scale: f32,
        background: u32,
    ) -> Option<Tile> {
        let step = (Page::TILE * scale).round() as u32;
        let top = u32::try_from(index).ok()?.checked_mul(step)?;
        let height = page.1.checked_sub(top)?.min(step);
        if height == 0 || page.0 == 0 {
            return None;
        }
        let renderer = match &mut self.renderer {
            Some((width, rows, renderer)) if (*width, *rows) == (page.0, height) => renderer,
            other => {
                let renderer = VelloCpuImageRenderer::new(page.0, height);
                &mut other.insert((page.0, height, renderer)).2
            }
        };
        let [_, red, green, blue] = background.to_be_bytes();
        let paper = Color::from_rgb8(red, green, blue);
        let mut pixels = Vec::new();
        // The painter skips whatever is outside of the scrolled view.
        let layout_scale = f64::from(document.viewport().scale());
        document.set_viewport_scroll(Point {
            x: 0.,
            y: f64::from(top) / layout_scale,
        });
        renderer.reset();
        renderer.render_to_vec(
            |scene| {
                let area = Rect::new(0., 0., f64::from(page.0), f64::from(height));
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    paper,
                    None,
                    &area,
                    AntiAliasing::Enabled,
                );
                paint_scene(scene, document, 1., page.0, height, 0, 0);
            },
            &mut pixels,
        );
        document.set_viewport_scroll(Point { x: 0., y: 0. });
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        Some(Tile {
            index,
            width: page.0,
            height,
            pixels,
        })
    }
}
