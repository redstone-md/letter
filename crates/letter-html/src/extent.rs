//! How large a page is, and the zoom at which it fits. A cell of a table keeps
//! to itself that its content is wider, so the width of the page alone would cut
//! most designed mail.

use blitz_dom::{BaseDocument, Node, NodeId, local_name};
use blitz_traits::shell::{ColorScheme, Viewport};
use style::{computed_values::position::T as Position, values::computed::Overflow};

use crate::{look::Look, shown::SMALLEST_PICTURE, surroundings::Surroundings};

/// Wide messages shrink to fit, but not below this.
const SMALLEST_ZOOM: f32 = 0.45;
/// How often a page is laid out again to find its zoom.
const MOST_TRIES: usize = 3;
/// Percentages of the window height would stretch short messages.
const WINDOW_HEIGHT: u32 = 1;
/// The canvas counts pixels with 16 bits, also across.
pub(crate) const WIDEST: f32 = 8192.;
/// A box this wide, compared with the window, frames the whole mail. What it
/// cuts off has no place in the design, but in a narrow window it is the design.
const FRAME: f32 = 0.9;
/// Boxes beyond so many windows were put out of sight by the sender.
const FAR: f32 = 4.;

/// Lays the page out so that it fits into the window, and returns its zoom.
pub(crate) fn fit(document: &mut BaseDocument, look: &Look) -> f32 {
    let mut zoom = 1.;
    for tries in 0.. {
        document.set_viewport(viewport(look, zoom));
        document.resolve_at_frame_time();
        // For its styles a page with a zoom stands in a wider window, which may
        // choose another design. So it is measured again.
        let window = look.width / zoom;
        let natural = width_of(document, window);
        if tries == MOST_TRIES || natural <= window + 1. || zoom <= SMALLEST_ZOOM {
            break;
        }
        zoom = (look.width / natural).max(SMALLEST_ZOOM);
    }
    zoom
}

pub(crate) fn height_of(document: &BaseDocument) -> f32 {
    document.try_root_element().map_or(0., |root| {
        root.final_layout().size.height.max(root.scroll_height())
    })
}

pub(crate) fn viewport(look: &Look, zoom: f32) -> Viewport {
    let width = (look.width.min(WIDEST) * look.scale).round() as u32;
    let mut viewport = Viewport::new(width, WINDOW_HEIGHT, look.scale, ColorScheme::Light);
    viewport.set_zoom(zoom);
    viewport
}

/// The right edge of what can be seen, in pixels of the page.
fn width_of(document: &BaseDocument, window: f32) -> f32 {
    let Some(root) = document.try_root_element() else {
        return 0.;
    };
    let mut around = Surroundings::new(document);
    let mut widest = root.final_layout().size.width.max(root.scroll_width());
    // Without recursion, because the sender chooses the depth.
    let mut open = vec![Place::beginning(root.id)];
    while let Some(Place {
        id,
        left,
        edge,
        frame,
    }) = open.pop()
    {
        let Some(node) = document.get_node(id) else {
            continue;
        };
        let layout = node.final_layout();
        let left = left + layout.location.x;
        let right = left + layout.size.width;
        if left >= window && is_lifted_out(node) {
            continue;
        }
        let is_near = right < window * FAR;
        let frame = if is_near && is_painted(node) {
            frame.max(right.min(edge))
        } else {
            frame
        };
        let reached = right.min(edge).max(frame);
        if reached > widest && is_near && has_content(node) && around.standing(id).is_shown() {
            widest = reached;
        }
        let is_cut = is_cut(node) && layout.size.width < window * FRAME;
        let edge = if is_cut { edge.min(right) } else { edge };
        let children = node.layout_children.borrow();
        let children = children.iter().flatten();
        open.extend(children.map(|id| Place {
            id: *id,
            left,
            edge,
            frame,
        }));
    }
    widest
}

/// A box that is still to be measured, and what those around it are like.
struct Place {
    id: NodeId,
    left: f32,
    /// Where what is further right is cut off.
    edge: f32,
    /// The right edge of the widest box whose border or colour is seen.
    frame: f32,
}

impl Place {
    fn beginning(id: NodeId) -> Self {
        Self {
            id,
            left: 0.,
            edge: f32::MAX,
            frame: 0.,
        }
    }
}

/// Whether the right edge of a box can be seen without anything in it.
fn is_painted(node: &Node) -> bool {
    node.primary_styles().is_some_and(|styles| {
        let color = &styles.get_background().background_color;
        let color = color.resolve_to_absolute(&styles.get_inherited_text().color);
        color.alpha > 0. || node.final_layout().border.right > 0.
    })
}

/// Whether a box shows something itself. Empty boxes only keep a distance.
fn has_content(node: &Node) -> bool {
    let size = node.final_layout().size;
    let is_seen = size.width >= SMALLEST_PICTURE && size.height >= SMALLEST_PICTURE;
    let is_picture = node.data.is_element_with_tag_name(&local_name!("img"));
    is_seen && (is_picture || node.flags.is_inline_root())
}

/// Such a box was put beside the mail to hide it.
fn is_lifted_out(node: &Node) -> bool {
    let styles = node.primary_styles();
    styles.is_some_and(|styles| styles.get_box().position == Position::Absolute)
}

fn is_cut(node: &Node) -> bool {
    node.primary_styles()
        .is_some_and(|styles| styles.get_box().overflow_x != Overflow::Visible)
}
