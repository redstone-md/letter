use gpui::{
    Bounds, Context, Corners, CursorStyle, DispatchPhase, Entity, Hitbox, HitboxBehavior, Hsla,
    IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Rgba, Window,
    canvas, point, prelude::*, px, size,
};
use letter_html::{Look, Page, PageColors, Pointer};

use super::DesignedLetter;
use crate::shared::{assets::FONT_FAMILY, palette::Palette};

/// Strips kept ready above and below the visible ones.
const SPARE_TILES: usize = 1;
/// Any width will do for a page that is not on screen.
const READING_WIDTH: f32 = 680.;
const PAPER_RADIUS: Pixels = px(9.);

impl DesignedLetter {
    /// Draws the strips that have arrived and passes on the pointer.
    pub(super) fn canvas(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let letter = cx.entity();
        let painted = letter.clone();
        canvas(
            move |bounds, window, cx| {
                let look = look(bounds.size.width.into(), window, cx);
                let shown = window.content_mask().bounds.intersect(&bounds);
                let visible = if shown.size.height > px(0.) {
                    let tile = |y: Pixels| (f32::from(y - bounds.top()) / Page::TILE) as usize;
                    tile(shown.top()).saturating_sub(SPARE_TILES)
                        ..tile(shown.bottom()) + SPARE_TILES + 1
                } else {
                    0..0
                };
                letter.update(cx, |letter, cx| letter.place(look, visible, cx));
                window.insert_hitbox(bounds, HitboxBehavior::Normal)
            },
            move |bounds, hitbox, window, cx| {
                paint(&painted, bounds, window, cx);
                let cursor = match painted.read(cx).hovered {
                    Some(_) => CursorStyle::PointingHand,
                    None => CursorStyle::Arrow,
                };
                window.set_cursor_style(cursor, &hitbox);
                follow_pointer(&painted, bounds, &hitbox, window);
            },
        )
        .size_full()
    }
}

impl DesignedLetter {
    /// Lays the page out for its words only. Nothing is drawn.
    pub fn read_only(&mut self, window: &Window, cx: &mut Context<Self>) {
        let look = look(READING_WIDTH, window, cx);
        self.place(look, 0..0, cx);
    }
}

fn look(width: f32, window: &Window, cx: &gpui::App) -> Look {
    let palette = Palette::of(cx);
    let hex = |color: Hsla| u32::from(Rgba::from(color)) >> 8;
    Look {
        width,
        scale: window.scale_factor(),
        font_family: FONT_FAMILY.into(),
        font_size: window
            .text_style()
            .font_size
            .to_pixels(window.rem_size())
            .into(),
        colors: PageColors {
            background: hex(palette.surface),
            text: hex(palette.text),
            link: hex(palette.accent),
            pen: hex(palette.pen),
            pen_active: hex(palette.pen_active),
        },
    }
}

fn paint(
    letter: &Entity<DesignedLetter>,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &gpui::App,
) {
    let letter = letter.read(cx);
    letter.marks.note(bounds);
    letter.bring_link(bounds);
    let last = (letter.height / Page::TILE).ceil() as usize;
    let scale = window.scale_factor();
    for (index, tile) in &letter.tiles {
        let pixels = tile.size(0);
        let place = Bounds::new(
            bounds.origin + point(px(0.), px(*index as f32 * Page::TILE)),
            size(
                px(pixels.width.0 as f32 / scale),
                px(pixels.height.0 as f32 / scale),
            ),
        );
        let mut corners = Corners::default();
        if letter.is_designed && *index == 0 {
            corners.top_left = PAPER_RADIUS;
            corners.top_right = PAPER_RADIUS;
        }
        if letter.is_designed && *index + 1 == last {
            corners.bottom_left = PAPER_RADIUS;
            corners.bottom_right = PAPER_RADIUS;
        }
        if let Err(error) = window.paint_image(place, place, corners, tile.clone(), 0, false) {
            tracing::warn!(%error, "a strip of a page was not painted");
        }
    }
}

fn follow_pointer(
    letter: &Entity<DesignedLetter>,
    bounds: Bounds<Pixels>,
    hitbox: &Hitbox,
    window: &mut Window,
) {
    let place = move |position: gpui::Point<Pixels>| {
        let inside = position - bounds.origin;
        (f32::from(inside.x), f32::from(inside.y))
    };
    window.on_mouse_event({
        let (letter, hitbox) = (letter.clone(), hitbox.clone());
        move |event: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble
                && event.button == MouseButton::Left
                && hitbox.is_hovered(window)
            {
                let (x, y) = place(event.position);
                let focus = letter.update(cx, |letter, _| {
                    letter.is_dragging = true;
                    letter.point(Pointer::Down(x, y));
                    letter.focus.clone()
                });
                window.focus(&focus, cx);
                // Otherwise the click would give the focus to a parent.
                window.prevent_default();
            }
        }
    });
    window.on_mouse_event({
        let (letter, hitbox) = (letter.clone(), hitbox.clone());
        move |event: &MouseMoveEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble {
                return;
            }
            let (x, y) = place(event.position);
            let is_over = hitbox.is_hovered(window);
            let letter = letter.read(cx);
            if letter.is_dragging {
                letter.point(Pointer::Drag(x, y));
            } else if is_over {
                letter.point(Pointer::Move(x, y));
            } else if letter.hovered.is_some() {
                letter.point(Pointer::Leave);
            }
        }
    });
    window.on_mouse_event({
        let letter = letter.clone();
        move |event: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Capture && letter.read(cx).is_dragging {
                let (x, y) = place(event.position);
                letter.update(cx, |letter, _| {
                    letter.is_dragging = false;
                    letter.point(Pointer::Up(x, y));
                });
            }
        }
    });
}
