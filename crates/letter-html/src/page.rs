use std::{
    ops::Range,
    sync::{
        Arc,
        mpsc::{self, Sender},
    },
};

use futures::channel::{
    mpsc::{UnboundedReceiver, unbounded},
    oneshot,
};

use crate::{
    engine::PageEngine,
    look::Look,
    outline::Outline,
    passages::{NewWords, Passage},
    phrase::Phrase,
    quotes::has_quotes,
    resources::PictureLoader,
    worker::{Command, Question, Worker},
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

/// Words to mark, under a number that the caller chose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    pub id: u64,
    pub phrase: Phrase,
}

/// A part of the page, in logical pixels from its top left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Where words stand that the reader looks for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Found {
    /// How often they stand in the page.
    pub total: usize,
    /// The places of the first [`Found::MOST`], in reading order, with one area
    /// for each line.
    pub places: Vec<Vec<Area>>,
}

impl Found {
    /// Nobody steps through more, and one letter stands in a page very often.
    pub const MOST: usize = 1000;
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
    /// Where the marks stand, one area for each line. Words that the page does
    /// not show have none.
    Marked(Vec<(u64, Vec<Area>)>),
    /// The page cannot be drawn or takes too long; its text version can still
    /// be shown. Nothing that was asked of the page is answered after it.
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

    /// Fails without a thread to spare, and while pages that take too long keep
    /// the computer busy. The text version can still be shown.
    pub fn open(
        source: PageSource,
        engine: &Arc<PageEngine>,
    ) -> std::io::Result<(Self, UnboundedReceiver<PageEvent>)> {
        engine.patience.check()?;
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

    /// Marks words, in place of those marked before. Answered with
    /// `PageEvent::Marked`, now and after each new layout.
    pub fn mark(&self, marks: Vec<Mark>) {
        self.send(Command::Mark(marks));
    }

    /// Draws one mark stronger than the others.
    pub fn activate(&self, mark: Option<u64>) {
        self.send(Command::Activate(mark));
    }

    /// What the page says and where, in the present layout. Ask again after
    /// `PageEvent::Layout`. Cancelled when the page cannot be shown.
    pub fn outline(&self) -> oneshot::Receiver<Outline> {
        self.ask(Question::Outline)
    }

    /// Finds words in the page and draws them marked until other words are
    /// searched for; no words end the search. The places belong to the present
    /// layout: ask again after `PageEvent::Layout`. Letter case and line breaks
    /// make no difference, and hidden text is not found.
    pub fn find(&self, words: impl Into<String>) -> oneshot::Receiver<Found> {
        let words = words.into();
        // Not together with the answer: a choice sent right after would be lost.
        self.choose(None);
        self.ask(|answer| Question::Find(words, answer))
    }

    /// Draws one of the found places stronger than the others.
    pub fn choose(&self, place: Option<usize>) {
        self.send(Command::Choose(place));
    }

    /// Draws a ring around a link. Links are counted from 0, in the order in
    /// which they stand in the outline.
    pub fn focus_link(&self, index: Option<usize>) {
        self.send(Command::Focus(index));
    }

    /// The visible text in the words of the sender, piece by piece and in
    /// reading order. Cancelled when the page cannot be shown.
    pub fn passages(&self) -> oneshot::Receiver<Vec<Passage>> {
        self.ask(Question::Passages)
    }

    /// Shows other words in the place of some passages, now and in each new
    /// layout. Links lead where they led before.
    pub fn put(&self, words: Vec<NewWords>) {
        self.send(Command::Put(words));
    }

    /// Shows the words of the sender again.
    pub fn restore(&self) {
        self.send(Command::Restore);
    }

    fn ask<T>(
        &self,
        question: impl FnOnce(oneshot::Sender<T>) -> Question,
    ) -> oneshot::Receiver<T> {
        let (answer, received) = oneshot::channel();
        self.send(Command::Ask(question(answer)));
        received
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
