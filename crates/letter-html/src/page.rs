use std::{
    ops::Range,
    sync::{
        Arc,
        mpsc::{self, Sender},
    },
};

use futures::channel::mpsc::{UnboundedReceiver, unbounded};

use crate::{
    engine::PageEngine,
    look::{Look, has_quotes},
    resources::PictureLoader,
    worker::{Command, Worker},
};

pub struct PageSource {
    pub markup: String,
    /// Pictures inside the message, by the name used in `cid:` addresses.
    pub images: Vec<(String, Vec<u8>)>,
    /// `None` keeps the sender from learning that the message was opened.
    pub loader: Option<Arc<dyn PictureLoader>>,
    /// Hides earlier messages repeated below the new text.
    pub hides_quotes: bool,
}

impl PageSource {
    pub fn has_quotes(&self) -> bool {
        has_quotes(&self.markup)
    }
}

/// A strip of the page as wide as the page, in BGRA.
pub struct Tile {
    pub index: usize,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

pub enum PageEvent {
    /// The page has a new size. Tiles that follow belong to it.
    Layout {
        /// In logical pixels of the screen.
        height: f32,
        /// Whether the sender chose the colours.
        is_designed: bool,
        /// Pictures left out because there is no loader.
        blocked: usize,
    },
    Tile(Tile),
    /// The address under the pointer.
    Hover(Option<String>),
    /// The user clicked a link.
    Open(String),
    Copied(String),
    /// The page cannot be drawn; its text version still can.
    Failed,
}

/// Positions are in logical pixels from the top left corner of the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pointer {
    Move(f32, f32),
    Drag(f32, f32),
    Down(f32, f32),
    Up(f32, f32),
    Leave,
}

/// An open page. It has a thread to itself, so a slow page holds up nothing
/// else. Dropping it closes the page.
pub struct Page {
    commands: Sender<Command>,
}

impl Page {
    /// Height of a tile in logical pixels.
    pub const TILE: f32 = 400.;

    pub fn open(
        source: PageSource,
        engine: &Arc<PageEngine>,
    ) -> std::io::Result<(Self, UnboundedReceiver<PageEvent>)> {
        let (commands, received) = mpsc::channel();
        let (events, updates) = unbounded();
        let sender = commands.clone();
        let shared = engine.clone();
        engine
            .threads
            .run(move || Worker::run(source, &shared, sender, &received, &events))?;
        Ok((Self { commands }, updates))
    }

    /// Lays the page out again. Must be called once before anything is drawn.
    pub fn set_look(&self, look: Look) {
        self.send(Command::Look(look));
    }

    /// Tiles to draw first and to keep up to date.
    pub fn show(&self, tiles: Range<usize>) {
        self.send(Command::Show(tiles));
    }

    pub fn point(&self, pointer: Pointer) {
        self.send(Command::Point(pointer));
    }

    /// Answers with `PageEvent::Copied` when text is selected.
    pub fn copy(&self) {
        self.send(Command::Copy);
    }

    fn send(&self, command: Command) {
        // The thread ends only after it reported a failure.
        self.commands.send(command).ok();
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        // Loaders still hold senders, so a closed channel is not enough.
        self.send(Command::Close);
    }
}
