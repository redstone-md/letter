use std::{
    ops::Range,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::Sender,
    },
};

use blitz_dom::{BaseDocument, DocumentConfig, NodeId, UserAgentStylesheet};
use blitz_html::HtmlDocument;
use blitz_traits::shell::{ColorScheme, Viewport};

use crate::{
    canvas::Canvas,
    engine::PageEngine,
    limits::{PageError, check_markup, check_siblings, check_tree, sibling_rules_within},
    links,
    look::{Look, is_designed},
    marks::{Overlay, Pens, Strong},
    outline::Outline,
    page::{Area, Found, Mark, Page, PageSource, Tile},
    passages::{NewWords, Passage, Passages},
    phrase, quotes,
    resources::PageResources,
    shown::Shown,
    worker::Command,
};

/// Wide messages shrink to fit, but not below this.
const SMALLEST_ZOOM: f32 = 0.45;
/// Percentages of the window height would stretch short messages.
const WINDOW_HEIGHT: u32 = 1;
/// The canvas counts pixels with 16 bits, also across.
const WIDEST: f32 = 8192.;

/// A parsed message and its layout for one look.
pub(crate) struct PageDocument {
    document: BaseDocument,
    canvas: Canvas,
    look: Look,
    zoom: f32,
    /// What the present layout shows, read when somebody asks.
    shown: Option<Shown>,
    overlay: Overlay,
    /// Read when somebody wants to replace words, before the first change.
    passages: Option<Passages>,
    blocked: Arc<AtomicUsize>,
    /// Rules that compare siblings, also in styles that arrived later.
    sibling_rules: Arc<AtomicUsize>,
    sibling_cubes: u64,
    pub is_designed: bool,
}

impl PageDocument {
    pub fn parse(
        source: &PageSource,
        look: Look,
        engine: &PageEngine,
        commands: Sender<Command>,
    ) -> Result<Self, PageError> {
        check_markup(&source.markup)?;
        let blocked = Arc::new(AtomicUsize::new(0));
        let sibling_rules = Arc::new(AtomicUsize::new(sibling_rules_within(&source.markup)));
        let resources = PageResources {
            images: source
                .images
                .iter()
                .map(|(id, data)| (id.clone(), data.clone().into()))
                .collect(),
            loader: source.loader.clone(),
            blocked: blocked.clone(),
            sibling_rules: sibling_rules.clone(),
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
        let mut document = HtmlDocument::from_html(&source.markup, config).into_inner();
        let sibling_cubes = check_tree(&document)?;
        if source.hides_quotes {
            quotes::mark(&mut document);
        }
        let mut page = Self {
            document,
            canvas: Canvas::default(),
            look,
            zoom: 1.,
            shown: None,
            overlay: Overlay::default(),
            passages: None,
            blocked,
            sibling_rules,
            sibling_cubes,
            is_designed,
        };
        page.lay_out()?;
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

    pub fn resize(&mut self, look: Look) -> Result<(), PageError> {
        self.look = look;
        self.lay_out()
    }

    pub fn lay_out(&mut self) -> Result<(), PageError> {
        let rules = self.sibling_rules.load(Ordering::Acquire);
        check_siblings(rules, self.sibling_cubes)?;
        self.shown = None;
        self.zoom = 1.;
        self.document.set_viewport(viewport(&self.look, 1.));
        self.document.resolve_at_frame_time();
        let natural = self.extent().0;
        if natural > self.look.width + 1. {
            self.zoom = (self.look.width / natural).max(SMALLEST_ZOOM);
            self.document.set_viewport(viewport(&self.look, self.zoom));
            self.document.resolve_at_frame_time();
        }
        Ok(())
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

    fn shown(&mut self) -> &Shown {
        self.shown
            .get_or_insert_with(|| Shown::read(&self.document, self.zoom))
    }

    /// Finds the words of the marks in the present layout.
    pub fn mark(&mut self, marks: &[Mark]) -> Vec<(u64, Vec<Area>)> {
        let shown = self.shown();
        let phrases = marks.iter().map(|mark| &mark.phrase);
        let ranges = shown.hidden.places(&shown.text, phrases);
        let places = self.places(&ranges);
        self.overlay.marked = marks.iter().map(|mark| mark.id).zip(places).collect();
        self.overlay.marked.clone()
    }

    /// Finds words that the reader typed, and draws them marked.
    pub fn find(&mut self, words: &str) -> Found {
        let ranges = phrase::everywhere(words, &self.shown().text);
        let places = self.places(&ranges[..ranges.len().min(Found::MOST)]);
        self.overlay.found.clone_from(&places);
        Found {
            total: ranges.len(),
            places,
        }
    }

    fn places(&mut self, ranges: &[Range<usize>]) -> Vec<Vec<Area>> {
        self.shown();
        let shown = self.shown.as_ref();
        shown.map_or_else(Vec::new, |shown| shown.places(&self.document, ranges))
    }

    pub fn outline(&mut self) -> Outline {
        self.shown();
        let shown = self.shown.as_ref();
        shown.map_or_else(Outline::default, |shown| {
            Outline::read(&self.document, shown)
        })
    }

    /// The visible text in the words of the sender.
    pub fn passages(&mut self) -> Vec<Passage> {
        self.read_passages();
        let passages = self.passages.as_ref();
        passages.map_or_else(Vec::new, Passages::list)
    }

    fn read_passages(&mut self) {
        if self.passages.is_none() {
            let pieces = self.shown().pieces.iter();
            let written = pieces.filter(|piece| piece.line.is_some());
            let elements = written.map(|piece| piece.node).collect();
            self.passages = Some(Passages::read(&self.document, &elements));
        }
    }

    /// The page must be laid out after it.
    pub fn put<'a>(&mut self, words: impl Iterator<Item = &'a NewWords>) {
        self.read_passages();
        if let Some(passages) = &mut self.passages {
            for words in words {
                passages.put(&mut self.document, words);
            }
        }
    }

    /// Back to the words of the sender. The page must be laid out after it.
    pub fn restore(&mut self) {
        if let Some(passages) = &self.passages {
            passages.restore(&mut self.document);
        }
    }

    /// Draws a ring around a link, counted as in the outline.
    pub fn focus_link(&mut self, index: Option<usize>) {
        self.overlay.ring = index.map_or_else(Vec::new, |index| {
            let mut links = self.outline().into_links();
            links.nth(index).map_or_else(Vec::new, |link| link.areas)
        });
    }

    pub fn draw(&mut self, index: usize, strong: Strong) -> Option<Tile> {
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
        self.overlay.draw(&mut tile, top, strong, pens);
        Some(tile)
    }

    /// The web or mail address a click at this point would open.
    pub fn link_at(&self, x: f32, y: f32) -> Option<String> {
        let node = self.document.hit(x / self.zoom, y / self.zoom)?.node_id;
        links::around(&self.document, node)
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
