//! How large a page is, and the zoom at which it fits. A cell of a table keeps
//! to itself that its content is wider, so the width of the page alone would cut
//! most designed mail.

use blitz_dom::{BaseDocument, CopyStyleGetters, Node, NodeId, local_name};
use blitz_traits::shell::{ColorScheme, Viewport};
use style::{
    computed_values::{direction::T as Direction, position::T as Position},
    values::computed::Overflow,
};

use crate::{look::Look, shown::SMALLEST_PICTURE, surroundings::Surroundings};

/// Wide messages shrink to fit, but not below this.
const SMALLEST_ZOOM: f32 = 0.45;
/// Each layout of a page with more boxes takes a second and longer.
const MANY_BOXES: usize = 20_000;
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
    let window = look.width;
    lay_out(document, look, window, 1.);
    let natural = Extent::of(document, window);
    if natural.width <= window + 1. {
        return 1.;
    }
    let zoom = (window / natural.width).max(SMALLEST_ZOOM);
    if natural.boxes <= MANY_BOXES {
        // A design of a fixed width stands right in a window of that width.
        let wider = window / zoom;
        lay_out(document, look, wider, zoom);
        if zoom <= SMALLEST_ZOOM || Extent::of(document, wider).width <= wider + 1. {
            return zoom;
        }
    }
    // A share of the window grows with it and would never fit. So the page stays
    // as it was and only its picture shrinks.
    lay_out(document, look, window, zoom);
    zoom
}

fn lay_out(document: &mut BaseDocument, look: &Look, window: f32, zoom: f32) {
    document.set_viewport(viewport(look, window * zoom, zoom));
    document.resolve_at_frame_time();
}

pub(crate) fn height_of(document: &BaseDocument) -> f32 {
    document.try_root_element().map_or(0., |root| {
        root.final_layout().size.height.max(root.scroll_height())
    })
}

/// A window of this width on the screen.
pub(crate) fn viewport(look: &Look, width: f32, zoom: f32) -> Viewport {
    let width = (width.min(WIDEST) * look.scale).round() as u32;
    let mut viewport = Viewport::new(width, WINDOW_HEIGHT, look.scale, ColorScheme::Light);
    viewport.set_zoom(zoom);
    viewport
}

/// What can be seen of a page, in its own pixels.
struct Extent {
    width: f32,
    boxes: usize,
}

impl Extent {
    fn of(document: &BaseDocument, window: f32) -> Self {
        let mut extent = Self {
            width: 0.,
            boxes: 0,
        };
        let Some(root) = document.try_root_element() else {
            return extent;
        };
        let mut around = Surroundings::new(document);
        let mut widest = root.final_layout().size.width.max(root.scroll_width());
        let mut leftmost = 0_f32;
        // Without recursion, because the sender chooses the depth.
        let mut open = vec![Place::beginning(root.id)];
        while let Some(place) = open.pop() {
            let Some(node) = document.get_node(place.id) else {
                continue;
            };
            extent.boxes += 1;
            let layout = node.final_layout();
            let left = place.left + layout.location.x;
            let right = left + layout.size.width;
            if (left >= window || right <= 0.) && is_lifted_out(node) {
                continue;
            }
            let is_near = right < window * FAR && left > -window * FAR;
            let (begins, ends) = (left.max(place.edges.0), right.min(place.edges.1));
            let frame = if is_near && is_painted(node) {
                (place.frame.0.min(begins), place.frame.1.max(ends))
            } else {
                place.frame
            };
            let reached = ends.max(frame.1);
            let begins_at = begins.min(frame.0);
            // Only in such a page is there anything to the left of its beginning.
            let is_before = begins_at < leftmost && is_written_from_the_right(node);
            if (reached > widest || is_before)
                && is_near
                && has_content(node)
                && around.standing(place.id).is_shown()
            {
                widest = widest.max(reached);
                leftmost = if is_before { begins_at } else { leftmost };
            }
            let is_cut = is_cut(node) && layout.size.width < window * FRAME;
            let edges = if is_cut { (begins, ends) } else { place.edges };
            let children = node.layout_children.borrow();
            let children = children.iter().flatten();
            open.extend(children.map(|id| Place {
                id: *id,
                left,
                edges,
                frame,
            }));
        }
        extent.width = widest - leftmost;
        extent
    }
}

/// A box that is still to be measured, and what those around it are like.
struct Place {
    id: NodeId,
    left: f32,
    /// Where what is further left or right is cut off.
    edges: (f32, f32),
    /// From where to where the boxes reach whose border or colour is seen.
    frame: (f32, f32),
}

impl Place {
    fn beginning(id: NodeId) -> Self {
        Self {
            id,
            left: 0.,
            edges: (f32::MIN, f32::MAX),
            frame: (0., 0.),
        }
    }
}

fn is_written_from_the_right(node: &Node) -> bool {
    let styles = node.primary_styles();
    styles.is_some_and(|styles| styles.clone_direction() == Direction::Rtl)
}

/// Whether the edges of a box can be seen without anything in it.
fn is_painted(node: &Node) -> bool {
    node.primary_styles().is_some_and(|styles| {
        let color = &styles.get_background().background_color;
        let color = color.resolve_to_absolute(&styles.get_inherited_text().color);
        let border = node.final_layout().border;
        color.alpha > 0. || border.right > 0. || border.left > 0.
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
