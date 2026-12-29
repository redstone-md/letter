//! What the elements around a node make of it. Each element is looked at once,
//! so that deep markup costs no more than long markup.

use std::{collections::HashMap, ops::Range};

use blitz_dom::{BaseDocument, Node, NodeId, local_name};
use style::{
    computed_values::{
        background_clip::single_value::T as BackgroundClip, visibility::T as Visibility,
    },
    properties::ComputedValues,
    values::computed::Overflow,
};

use crate::{links, page::Area};

/// Below this nothing of a colour is left on the screen.
const FAINTEST: f32 = 0.02;

/// A side of the page that nothing cuts.
const ENDLESS: Range<f32> = f32::MIN / 4.0..f32::MAX / 4.0;

/// The part of the page that can be scrolled to.
const PAGE: Area = Area {
    x: 0.,
    y: 0.,
    width: f32::MAX,
    height: f32::MAX,
};

#[derive(Clone, Copy)]
pub(crate) struct Standing {
    /// The heading around it and its level.
    pub heading: Option<(NodeId, u8)>,
    pub is_in_list: bool,
    /// The link around it, if it may be opened.
    pub link: Option<NodeId>,
    opacity: f32,
    is_visible: bool,
    has_ink: bool,
    /// The letters are cut out of a background, as in a heading with a gradient.
    is_cut_out: bool,
}

impl Standing {
    const PAGE: Self = Self {
        heading: None,
        is_in_list: false,
        link: None,
        opacity: 1.,
        is_visible: true,
        has_ink: true,
        is_cut_out: false,
    };

    /// Whether the styles leave a box to be seen.
    pub fn is_shown(self) -> bool {
        self.is_visible && self.opacity > FAINTEST
    }

    /// The same for letters.
    pub fn is_written(self) -> bool {
        self.is_shown() && (self.has_ink || self.is_cut_out)
    }

    fn within(self, node: &Node) -> Self {
        let mut inner = self;
        if let Some(styles) = node.primary_styles() {
            inner.opacity *= styles.get_effects().opacity;
            inner.is_visible = styles.get_inherited_box().visibility == Visibility::Visible;
            inner.has_ink = has_ink(&styles);
            inner.is_cut_out |= is_cut_out(&styles);
        }
        if let Some(transform) = node.transform().as_deref()
            && transform.determinant().abs() < f64::from(FAINTEST * FAINTEST)
        {
            inner.opacity = 0.;
        }
        if let Some(address) = links::address(node) {
            inner.link = address.map(|_| node.id);
        }
        if let Some(level) = heading_level(node) {
            inner.heading = Some((node.id, level));
        }
        inner.is_in_list |= node.data.is_element_with_tag_name(&local_name!("li"));
        inner
    }
}

fn has_ink(styles: &ComputedValues) -> bool {
    let text = styles.get_inherited_text();
    let fill = text
        ._webkit_text_fill_color
        .resolve_to_absolute(&text.color);
    fill.alpha > FAINTEST || !text.text_shadow.0.is_empty()
}

fn is_cut_out(styles: &ComputedValues) -> bool {
    let clips = &styles.get_background().background_clip.0;
    clips.contains(&BackgroundClip::Text)
}

fn heading_level(node: &Node) -> Option<u8> {
    let levels = [
        local_name!("h1"),
        local_name!("h2"),
        local_name!("h3"),
        local_name!("h4"),
        local_name!("h5"),
        local_name!("h6"),
    ];
    let level = (1..).zip(&levels);
    level
        .into_iter()
        .find(|(_, name)| node.data.is_element_with_tag_name(*name))
        .map(|(level, _)| level)
}

pub(crate) struct Surroundings<'a> {
    document: &'a BaseDocument,
    standings: HashMap<NodeId, Standing>,
    windows: HashMap<NodeId, Option<Area>>,
}

impl<'a> Surroundings<'a> {
    pub fn new(document: &'a BaseDocument) -> Self {
        Self {
            document,
            standings: HashMap::new(),
            windows: HashMap::new(),
        }
    }

    pub fn standing(&mut self, node: NodeId) -> Standing {
        let outer = |node: &Node| node.parent;
        let enter = |standing: Standing, node: &Node| standing.within(node);
        inherit(
            self.document,
            &mut self.standings,
            node,
            Standing::PAGE,
            outer,
            enter,
        )
    }

    /// The part of the page in which the content of a box can be seen; `None`
    /// when it is cut off altogether.
    pub fn window(&mut self, node: NodeId) -> Option<Area> {
        let enter = |window: Option<Area>, node: &Node| match cut(node) {
            Some(own) => window
                .and_then(|window| own.inside(window))
                .filter(|window| window.has_room()),
            None => window,
        };
        inherit(
            self.document,
            &mut self.windows,
            node,
            Some(PAGE),
            Node::containing_block,
            enter,
        )
    }
}

/// The box that a node cuts its content to. The page itself is never cut: it is
/// as high as what it holds.
fn cut(node: &Node) -> Option<Area> {
    let is_page = node.data.is_element_with_tag_name(&local_name!("html"))
        || node.data.is_element_with_tag_name(&local_name!("body"));
    let styles = node.primary_styles().filter(|_| !is_page)?;
    let styles = styles.get_box();
    let is_cut = |overflow| overflow != Overflow::Visible;
    let (across, down) = (is_cut(styles.overflow_x), is_cut(styles.overflow_y));
    let own = box_of(node);
    let side = |is_cut: bool, start: f32, size: f32| {
        if is_cut { start..start + size } else { ENDLESS }
    };
    let (columns, rows) = (
        side(across, own.x, own.width),
        side(down, own.y, own.height),
    );
    (across || down).then_some(Area {
        x: columns.start,
        y: rows.start,
        width: columns.end - columns.start,
        height: rows.end - rows.start,
    })
}

pub(crate) fn box_of(node: &Node) -> Area {
    let (origin, size) = (node.absolute_position(0., 0.), node.final_layout().size);
    Area {
        x: origin.x,
        y: origin.y,
        width: size.width,
        height: size.height,
    }
}

/// A value that every element passes on to what is inside of it.
fn inherit<T: Copy>(
    document: &BaseDocument,
    known: &mut HashMap<NodeId, T>,
    node: NodeId,
    outermost: T,
    outer: impl Fn(&Node) -> Option<NodeId>,
    enter: impl Fn(T, &Node) -> T,
) -> T {
    let mut path = Vec::new();
    let mut next = Some(node);
    let mut value = outermost;
    while let Some(id) = next {
        if let Some(found) = known.get(&id) {
            value = *found;
            break;
        }
        let Some(node) = document.get_node(id) else {
            break;
        };
        path.push(node);
        next = outer(node);
    }
    for node in path.into_iter().rev() {
        value = enter(value, node);
        known.insert(node.id, value);
    }
    value
}
