//! What a window needs where the system draws no frame around it.

use gpui::{
    AnyElement, App, CursorStyle, Decorations, Div, Hsla, MouseButton, PathBuilder, Pixels,
    ResizeEdge, Window, WindowControlArea, canvas, div, point, prelude::*, px,
};
use rust_i18n::t;

use crate::shared::{
    palette::Palette,
    ui::{IconName, dp, icon},
};

/// Room for the three buttons that macOS keeps at the left.
pub const LEADING_SPACE: f32 = if cfg!(target_os = "macos") { 76. } else { 8. };

/// Width of the strip that resizes the window.
const GRIP: Pixels = px(4.);
const CORNER: Pixels = px(8.);

/// Lets a strip move the window, like a title bar does.
pub fn draggable(strip: Div) -> Div {
    let strip = strip.window_control_area(WindowControlArea::Drag);
    if cfg!(windows) {
        // The system moves the window by itself.
        return strip;
    }
    strip.on_mouse_down(MouseButton::Left, |event, window, _| {
        if event.click_count < 2 {
            window.start_window_move();
        } else if cfg!(target_os = "macos") {
            window.titlebar_double_click();
        } else {
            window.zoom_window();
        }
    })
}

/// Minimise, maximise and close, where the system does not offer them.
/// `close` asks before the window goes.
pub fn window_buttons(
    window: &Window,
    close: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Option<Div> {
    let is_bare = matches!(window.window_decorations(), Decorations::Client { .. });
    if cfg!(target_os = "macos") || !(cfg!(windows) || is_bare) {
        return None;
    }
    let buttons = [
        control(
            "minimize",
            IconName::Minimize,
            WindowControlArea::Min,
            |window, _| window.minimize_window(),
            cx,
        ),
        control(
            "maximize",
            IconName::Maximize,
            WindowControlArea::Max,
            |window, _| window.zoom_window(),
            cx,
        ),
        control(
            "close",
            IconName::Close,
            WindowControlArea::Close,
            close,
            cx,
        ),
    ];
    Some(div().flex().flex_none().children(buttons))
}

fn control(
    name: &'static str,
    symbol: IconName,
    area: WindowControlArea,
    act: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let palette = Palette::of(cx);
    div()
        .id(name)
        .role(gpui::Role::Button)
        .aria_label(t!(format!("window.{name}")).into_owned())
        .occlude()
        .w(dp(44.))
        .h(dp(40.))
        .flex()
        .items_center()
        .justify_center()
        .hover(|style| style.bg(palette.desk_hover))
        .window_control_area(area)
        .when(!cfg!(windows), |this| {
            this.on_click(move |_, window, cx| act(window, cx))
        })
        .child(icon(symbol, dp(14.), palette.desk_muted))
        .into_any_element()
}

/// Resizes a window without a frame of its own at its edges. Goes on top.
pub fn resize_grips(window: &Window) -> Option<Div> {
    let Decorations::Client { tiling } = window.window_decorations() else {
        return None;
    };
    if tiling.is_tiled() || window.is_maximized() {
        return None;
    }
    let strip = |edge, cursor| {
        div().absolute().occlude().cursor(cursor).on_mouse_down(
            MouseButton::Left,
            move |_, window, _| {
                window.start_window_resize(edge);
            },
        )
    };
    let row = |edge| {
        strip(edge, CursorStyle::ResizeUpDown)
            .left(CORNER)
            .right(CORNER)
            .h(GRIP)
    };
    let column = |edge| {
        strip(edge, CursorStyle::ResizeLeftRight)
            .top(CORNER)
            .bottom(CORNER)
            .w(GRIP)
    };
    let falling = |edge| strip(edge, CursorStyle::ResizeUpLeftDownRight).size(CORNER);
    let rising = |edge| strip(edge, CursorStyle::ResizeUpRightDownLeft).size(CORNER);
    let none = px(0.);
    Some(div().children([
        row(ResizeEdge::Top).top(none),
        row(ResizeEdge::Bottom).bottom(none),
        column(ResizeEdge::Left).left(none),
        column(ResizeEdge::Right).right(none),
        falling(ResizeEdge::TopLeft).top(none).left(none),
        falling(ResizeEdge::BottomRight).bottom(none).right(none),
        rising(ResizeEdge::TopRight).top(none).right(none),
        rising(ResizeEdge::BottomLeft).bottom(none).left(none),
    ]))
}

/// Covers what stands out at the lower corners of the sheet: children are
/// clipped to its rectangle, not to its round corners.
pub fn sheet_corners(radius: Pixels, desk: Hsla) -> Div {
    let corner = |is_left: bool| {
        canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let (left, right) = (bounds.left(), bounds.right());
                let (top, bottom) = (bounds.top(), bounds.bottom());
                let (outer, inner) = if is_left {
                    (left, right)
                } else {
                    (right, left)
                };
                let mut path = PathBuilder::fill();
                path.move_to(point(outer, top));
                path.line_to(point(outer, bottom));
                path.line_to(point(inner, bottom));
                let radii = point(radius, radius);
                path.arc_to(radii, px(0.), false, is_left, point(outer, top));
                path.close();
                if let Ok(path) = path.build() {
                    window.paint_path(path, desk);
                }
            },
        )
        .size(radius)
    };
    div()
        .absolute()
        .bottom_0()
        .left_0()
        .w_full()
        .flex()
        .justify_between()
        .child(corner(true))
        .child(corner(false))
}
