use std::{collections::BTreeMap, ops::Range, sync::Arc};

use futures::{StreamExt, channel::mpsc::UnboundedReceiver};
use gpui::{
    AppContext, ClipboardItem, Context, EventEmitter, FocusHandle, Focusable, RenderImage, Task,
    Window,
};
use image::{Frame, RgbaImage};
use letter_html::{Look, Page, PageEngine, PageEvent, PageSource, PictureLoader, Pointer, Tile};
use letter_mail::{MailStore, MessageId};

use super::{CopySelection, marks::Marks, reading::Reading, words::PageWords};

/// Space kept for a page until its height is known.
const EXPECTED_HEIGHT: f32 = 160.;

pub struct LetterOptions {
    pub message: MessageId,
    pub store: Arc<MailStore>,
    pub engine: Arc<PageEngine>,
    pub loader: Option<Arc<dyn PictureLoader>>,
    /// Whether to offer showing pictures of this sender from now on.
    pub can_trust: bool,
    pub hides_quotes: bool,
}

/// What the user asked for, answered by whoever holds the letter.
pub enum LetterEvent {
    ShowPictures,
    TrustSender,
    ShowQuotes,
    /// A page was opened, with the words of the sender.
    Opened,
    /// The passages that somebody asked for are here.
    Passages,
    /// A click on a link.
    Follow(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum State {
    Opening,
    Ready,
    Failed,
}

/// One message drawn by the page engine, strip by strip.
pub struct DesignedLetter {
    pub(super) state: State,
    pub(super) page: Option<Page>,
    pub(super) marks: Marks,
    pub(super) reading: Reading,
    pub(super) words: PageWords,
    pub(super) height: f32,
    /// Its height is known, and its strips are drawn when they come in sight.
    is_laid_out: bool,
    pub(super) is_designed: bool,
    pub(super) blocked: usize,
    pub can_trust: bool,
    pub(super) hides_quotes: bool,
    pub(super) tiles: BTreeMap<usize, Arc<RenderImage>>,
    visible: Range<usize>,
    look: Option<Look>,
    /// Address under the pointer.
    pub(super) hovered: Option<String>,
    pub(super) is_dragging: bool,
    pub(super) focus: FocusHandle,
    /// Receives what the page reports, until the page is replaced.
    _events: Task<()>,
}

impl EventEmitter<LetterEvent> for DesignedLetter {}

impl Focusable for DesignedLetter {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl DesignedLetter {
    pub fn new(options: LetterOptions, cx: &mut Context<Self>) -> Self {
        cx.on_release(|this, cx| {
            for (_, tile) in std::mem::take(&mut this.tiles) {
                cx.drop_image(tile, None);
            }
        })
        .detach();
        let mut letter = Self {
            state: State::Opening,
            page: None,
            marks: Marks::default(),
            reading: Reading::default(),
            words: PageWords::default(),
            height: EXPECTED_HEIGHT,
            is_laid_out: false,
            is_designed: false,
            blocked: 0,
            can_trust: false,
            hides_quotes: false,
            tiles: BTreeMap::new(),
            visible: 0..0,
            look: None,
            hovered: None,
            is_dragging: false,
            focus: cx.focus_handle(),
            _events: Task::ready(()),
        };
        letter.open(options, cx);
        letter
    }

    /// Opens the page, or opens it again with other options. What is on screen
    /// stays until its replacement is drawn.
    pub fn open(&mut self, options: LetterOptions, cx: &mut Context<Self>) {
        self.can_trust = options.can_trust;
        let opening = cx.background_spawn(async move { open_page(options) });
        self._events = cx.spawn(async move |this, cx| {
            let (page, mut events, hides_quotes) = match opening.await {
                Ok(opened) => opened,
                Err(error) => {
                    tracing::warn!(%error, "a message is shown as text");
                    this.update(cx, |this, cx| this.fail(cx)).ok();
                    return;
                }
            };
            let kept = this.update(cx, |this, cx| {
                this.hides_quotes = hides_quotes;
                if let Some(look) = &this.look {
                    page.set_look(look.clone());
                    page.show(this.visible.clone());
                }
                this.marks.send(&page);
                this.page = Some(page);
                this.words = PageWords::default();
                cx.emit(LetterEvent::Opened);
                cx.notify();
            });
            if kept.is_err() {
                return;
            }
            while let Some(event) = events.next().await {
                if this.update(cx, |this, cx| this.apply(event, cx)).is_err() {
                    return;
                }
            }
            // The page ended by itself, before anything was drawn.
            this.update(cx, |this, cx| {
                if this.state == State::Opening {
                    this.fail(cx);
                }
            })
            .ok();
        });
    }

    /// Whether something is on its way to the screen. Out of sight nothing is
    /// drawn, so nothing is waited for.
    pub(super) fn is_coming(&self) -> bool {
        let is_in_sight = !self.is_laid_out || !self.visible.is_empty();
        self.state == State::Opening && is_in_sight
    }

    /// The text version has to be shown instead.
    pub fn has_failed(&self) -> bool {
        self.state == State::Failed
    }

    fn fail(&mut self, cx: &mut Context<Self>) {
        self.state = State::Failed;
        cx.notify();
    }

    fn apply(&mut self, event: PageEvent, cx: &mut Context<Self>) {
        match event {
            PageEvent::Layout {
                height,
                is_designed,
                blocked,
            } => {
                self.height = height;
                self.is_laid_out = true;
                self.is_designed = is_designed;
                self.blocked = blocked;
                let count = (height / Page::TILE).ceil() as usize;
                self.drop_tiles(|index| index >= count, cx);
                self.read_outline(cx);
            }
            PageEvent::Tile(tile) => {
                self.state = State::Ready;
                self.keep(tile, cx);
            }
            PageEvent::Hover(link) => self.hovered = link,
            PageEvent::Open(link) => cx.emit(LetterEvent::Follow(link)),
            PageEvent::Copied(text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
            PageEvent::Marked(places) => self.marks.placed(places),
            PageEvent::Failed => self.fail(cx),
        }
        cx.notify();
    }

    fn keep(&mut self, tile: Tile, cx: &mut Context<Self>) {
        let Some(pixels) = RgbaImage::from_raw(tile.width, tile.height, tile.pixels) else {
            return;
        };
        let image = Arc::new(RenderImage::new(vec![Frame::new(pixels)]));
        if let Some(outdated) = self.tiles.insert(tile.index, image) {
            cx.drop_image(outdated, None);
        }
    }

    fn drop_tiles(&mut self, is_unused: impl Fn(usize) -> bool, cx: &mut Context<Self>) {
        for (_, tile) in self.tiles.extract_if(.., |index, _| is_unused(*index)) {
            cx.drop_image(tile, None);
        }
    }

    /// Tells the page where it is; called before every frame.
    pub(super) fn place(&mut self, look: Look, visible: Range<usize>, cx: &mut Context<Self>) {
        let has_new_look = self.look.as_ref() != Some(&look);
        if has_new_look {
            self.look = Some(look.clone());
        }
        let has_moved = self.visible != visible;
        if has_moved {
            self.visible = visible.clone();
            self.drop_tiles(|index| !visible.contains(&index), cx);
        }
        if let Some(page) = &self.page {
            if has_new_look {
                page.set_look(look);
            }
            if has_moved {
                page.show(visible);
            }
        }
    }

    pub(super) fn point(&self, pointer: Pointer) {
        if let Some(page) = &self.page {
            page.point(pointer);
        }
    }

    pub(super) fn copy(&mut self, _: &CopySelection, _: &mut Window, _: &mut Context<Self>) {
        if let Some(page) = &self.page {
            page.copy();
        }
    }
}

/// Also tells whether earlier messages are hidden in the page.
fn open_page(options: LetterOptions) -> anyhow::Result<(Page, UnboundedReceiver<PageEvent>, bool)> {
    let html = options.store.html(options.message)?.unwrap_or_default();
    let source = PageSource {
        markup: html.markup,
        images: html
            .images
            .into_iter()
            .map(|image| (image.content_id, image.data))
            .collect(),
        loader: options.loader,
        hides_quotes: options.hides_quotes,
    };
    let hides_quotes = options.hides_quotes && source.has_quotes();
    let (page, events) = Page::open(source, &options.engine)?;
    Ok((page, events, hides_quotes))
}
