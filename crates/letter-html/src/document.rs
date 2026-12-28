use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
    mpsc::Sender,
};

use blitz_dom::{BaseDocument, DocumentConfig, NodeId, UserAgentStylesheet, local_name};
use blitz_html::HtmlDocument;
use blitz_traits::shell::{ColorScheme, Viewport};
use thiserror::Error;
use url::Url;

use crate::{
    canvas::Canvas,
    engine::PageEngine,
    look::{Look, is_designed},
    marks::{self, Pens},
    page::{Area, Mark, Page, PageSource, Tile},
    resources::PageResources,
    worker::Command,
};

const LARGEST_MARKUP: usize = 8 * 1024 * 1024;
/// Far beyond real mail, and safe for the stack of a page.
const DEEPEST: usize = 512;
/// Parsing time grows with the square of the depth, so hopeless markup is
/// refused before that. Sloppy but real mail leaves a few tags open.
const MOST_UNCLOSED: usize = 2000;
/// Wide messages shrink to fit, but not below this.
const SMALLEST_ZOOM: f32 = 0.45;
/// Percentages of the window height would stretch short messages.
const WINDOW_HEIGHT: u32 = 1;
/// The canvas counts pixels with 16 bits, also across.
const WIDEST: f32 = 8192.;

#[derive(Debug, Error)]
pub(crate) enum PageError {
    #[error("the markup is too large")]
    TooLarge,
    #[error("the markup is nested too deeply")]
    TooDeep,
}

/// A parsed message and its layout for one look.
pub(crate) struct PageDocument {
    document: BaseDocument,
    canvas: Canvas,
    look: Look,
    zoom: f32,
    marked: Vec<(u64, Vec<Area>)>,
    blocked: Arc<AtomicUsize>,
    pub is_designed: bool,
}

impl PageDocument {
    pub fn parse(
        source: &PageSource,
        look: Look,
        engine: &PageEngine,
        commands: Sender<Command>,
    ) -> Result<Self, PageError> {
        if source.markup.len() > LARGEST_MARKUP {
            return Err(PageError::TooLarge);
        }
        if unclosed(&source.markup) > MOST_UNCLOSED {
            return Err(PageError::TooDeep);
        }
        let blocked = Arc::new(AtomicUsize::new(0));
        let resources = PageResources {
            images: source
                .images
                .iter()
                .map(|(id, data)| (id.clone(), data.clone().into()))
                .collect(),
            loader: source.loader.clone(),
            blocked: blocked.clone(),
            commands,
        };
        let is_designed = is_designed(&source.markup);
        let config = DocumentConfig {
            viewport: Some(viewport(&look, 1.)),
            ua_stylesheets: vec![
                UserAgentStylesheet::default_sheet(),
                UserAgentStylesheet::parse(&look.stylesheet(is_designed, source.hides_quotes)),
            ],
            net_provider: Some(Arc::new(resources)),
            font_ctx: Some(engine.fonts()),
            // Frames are not loaded beyond a limit, and this is above it.
            subdocument_depth: usize::MAX / 2,
            ..DocumentConfig::default()
        };
        let document = HtmlDocument::from_html(&source.markup, config).into_inner();
        if depth(&document) > DEEPEST {
            return Err(PageError::TooDeep);
        }
        let mut page = Self {
            document,
            canvas: Canvas::default(),
            look,
            zoom: 1.,
            marked: Vec::new(),
            blocked,
            is_designed,
        };
        page.lay_out();
        Ok(page)
    }

    /// Whether another width or scale is all that separates the looks.
    pub fn can_resize_to(&self, look: &Look) -> bool {
        let same = Look {
            width: look.width,
            scale: look.scale,
            ..self.look.clone()
        };
        same == *look || (self.is_designed && same.font_size == look.font_size)
    }

    pub fn resize(&mut self, look: Look) {
        self.look = look;
        self.lay_out();
    }

    pub fn lay_out(&mut self) {
        self.zoom = 1.;
        self.document.set_viewport(viewport(&self.look, 1.));
        self.document.resolve_at_frame_time();
        let natural = self.extent().0;
        if natural > self.look.width + 1. {
            self.zoom = (self.look.width / natural).max(SMALLEST_ZOOM);
            self.document.set_viewport(viewport(&self.look, self.zoom));
            self.document.resolve_at_frame_time();
        }
    }

    /// Width and height of everything in the page, in its own pixels.
    fn extent(&self) -> (f32, f32) {
        self.document.try_root_element().map_or((0., 0.), |root| {
            let size = root.final_layout().size;
            (
                size.width.max(root.scroll_width()),
                size.height.max(root.scroll_height()),
            )
        })
    }

    /// Height on screen, in logical pixels.
    pub fn height(&self) -> f32 {
        self.extent().1 * self.zoom
    }

    pub fn blocked(&self) -> usize {
        self.blocked.load(Ordering::Relaxed)
    }

    /// Finds the words of the marks in the present layout.
    pub fn mark(&mut self, marks: &[Mark]) -> Vec<(u64, Vec<Area>)> {
        self.marked = marks::place(&self.document, marks, self.zoom);
        self.marked.clone()
    }

    pub fn draw(&mut self, index: usize, active: Option<u64>) -> Option<Tile> {
        let scale = self.look.scale;
        let size = (
            (self.look.width.min(WIDEST) * scale).round() as u32,
            (self.height() * scale).ceil() as u32,
        );
        let colors = self.look.colors_for(self.is_designed);
        let document = &mut self.document;
        let mut tile = self
            .canvas
            .draw(document, index, size, scale, colors.background)?;
        let pens = Pens {
            own: (!self.is_designed).then_some(colors),
            scale,
        };
        let top = index as f32 * Page::TILE;
        let (chosen, others): (Vec<_>, Vec<_>) =
            self.marked.iter().partition(|(id, _)| Some(*id) == active);
        for (_, areas) in &others {
            // One pen goes over the same words only once.
            let is_covered = |area: &Area| chosen.iter().any(|(_, over)| over.contains(area));
            for area in areas.iter().filter(|area| !is_covered(area)) {
                marks::draw(&mut tile, top, area, false, pens);
            }
        }
        for area in chosen.iter().flat_map(|(_, areas)| areas) {
            marks::draw(&mut tile, top, area, true, pens);
        }
        Some(tile)
    }

    /// The web or mail address a click at this point would open.
    pub fn link_at(&self, x: f32, y: f32) -> Option<String> {
        let mut node = self.document.hit(x / self.zoom, y / self.zoom)?.node_id;
        loop {
            let current = self.document.get_node(node)?;
            let target = current
                .data
                .is_element_with_tag_name(&local_name!("a"))
                .then(|| current.attr(local_name!("href")))
                .flatten();
            if let Some(target) = target {
                let url = Url::parse(target.trim()).ok()?;
                return matches!(url.scheme(), "http" | "https" | "mailto").then(|| url.into());
            }
            node = current.parent?;
        }
    }

    fn text_at(&self, x: f32, y: f32) -> Option<(NodeId, usize)> {
        self.document
            .find_text_position(x / self.zoom, y / self.zoom)
    }

    /// Starts a selection; returns whether an earlier one disappeared.
    pub fn select_from(&mut self, x: f32, y: f32) -> bool {
        let had_selection = self.document.has_text_selection();
        self.document.clear_text_selection();
        if let Some((node, offset)) = self.text_at(x, y) {
            self.document.set_text_selection(node, offset, node, offset);
        }
        had_selection
    }

    /// Returns whether the selection changed.
    pub fn select_to(&mut self, x: f32, y: f32) -> bool {
        let before = self.document.get_text_selection_ranges();
        self.document
            .extend_text_selection_to_point(x / self.zoom, y / self.zoom);
        self.document.get_text_selection_ranges() != before
    }

    pub fn selected_text(&self) -> Option<String> {
        self.document.get_selected_text()
    }
}

fn viewport(look: &Look, zoom: f32) -> Viewport {
    let width = (look.width.min(WIDEST) * look.scale).round() as u32;
    let mut viewport = Viewport::new(width, WINDOW_HEIGHT, look.scale, ColorScheme::Light);
    viewport.set_zoom(zoom);
    viewport
}

/// Layout is recursive, so the depth is measured without recursion.
fn depth(document: &BaseDocument) -> usize {
    let mut deepest = 0;
    let mut open = vec![(document.root_node().id, 1)];
    while let Some((id, level)) = open.pop() {
        deepest = deepest.max(level);
        if let Some(node) = document.get_node(id) {
            open.extend(node.children.iter().map(|child| (*child, level + 1)));
        }
    }
    deepest
}

/// The most elements open at once, roughly: tags that need no closing tag are
/// left out.
fn unclosed(markup: &str) -> usize {
    const NEVER_CLOSED: &[&str] = &[
        "area", "base", "br", "col", "hr", "img", "input", "li", "link", "meta", "option", "p",
        "td", "th", "tr", "wbr",
    ];
    let (mut open, mut most) = (0_usize, 0);
    for tag in markup.split('<').skip(1) {
        let is_closing = tag.starts_with('/');
        let name = tag.trim_start_matches('/');
        let length = name
            .find(|letter: char| !letter.is_ascii_alphanumeric())
            .unwrap_or(name.len());
        let name = &name[..length];
        if name.is_empty()
            || NEVER_CLOSED
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case(name))
        {
            continue;
        }
        open = if is_closing {
            open.saturating_sub(1)
        } else {
            open + 1
        };
        most = most.max(open);
    }
    most
}
