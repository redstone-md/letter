mod pointing;

use std::{
    collections::{BTreeMap, HashMap},
    ops::Range,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::mpsc::{Receiver, Sender, TryRecvError},
};

use futures::channel::{mpsc::UnboundedSender, oneshot};

use crate::{
    document::PageDocument,
    engine::PageEngine,
    limits::PageError,
    look::Look,
    marks::Strong,
    outline::Outline,
    page::{Found, Mark, PageEvent, PageSource, Pointer},
    passages::{NewWords, Passage},
    threads::Outcome,
};

pub(crate) enum Command {
    Look(Look),
    Show(Range<usize>),
    Point(Pointer),
    Copy,
    Mark(Vec<Mark>),
    Activate(Option<u64>),
    Choose(Option<usize>),
    Focus(Option<usize>),
    Ask(Question),
    Put(Vec<NewWords>),
    Restore,
    /// A picture or a stylesheet arrived.
    Refresh,
    Close,
}

/// Asked of the layout that is due, so it waits for that.
pub(crate) enum Question {
    Outline(oneshot::Sender<Outline>),
    Find(String, oneshot::Sender<Found>),
    Passages(oneshot::Sender<Vec<Passage>>),
}

/// Owns the document of one page and draws what is visible.
pub(crate) struct Worker<'a> {
    source: PageSource,
    engine: &'a PageEngine,
    commands: Sender<Command>,
    events: &'a UnboundedSender<PageEvent>,
    page: Option<PageDocument>,
    next_look: Option<Look>,
    needs_layout: bool,
    marks: Vec<Mark>,
    strong: Strong,
    /// Words that the reader looks for; empty when there are none.
    search: String,
    /// The link that the keyboard is on.
    focused: Option<usize>,
    questions: Vec<Question>,
    /// Replaced passages, kept for the next document of this page.
    put: BTreeMap<usize, NewWords>,
    visible: Range<usize>,
    /// Grows with every change. A tile drawn before it is out of date.
    revision: u64,
    drawn: HashMap<usize, u64>,
    hovered: Option<String>,
    /// The link under the button when it went down.
    pressed: Option<String>,
}

impl<'a> Worker<'a> {
    /// Runs until the page is closed. The engine is young: whatever goes
    /// wrong in it must cost this page only.
    pub fn run(
        source: PageSource,
        engine: &'a PageEngine,
        commands: Sender<Command>,
        received: &Receiver<Command>,
        events: &'a UnboundedSender<PageEvent>,
    ) -> Outcome {
        let mut worker = Self {
            source,
            engine,
            commands,
            events,
            page: None,
            next_look: None,
            needs_layout: false,
            marks: Vec::new(),
            strong: Strong::default(),
            search: String::new(),
            focused: None,
            questions: Vec::new(),
            put: BTreeMap::new(),
            visible: 0..0,
            revision: 0,
            drawn: HashMap::new(),
            hovered: None,
            pressed: None,
        };
        let outcome = catch_unwind(AssertUnwindSafe(|| worker.work(received)));
        match outcome {
            Ok(Ok(())) => Outcome::Done,
            Ok(Err(error)) => {
                tracing::warn!(%error, "a message is shown as text");
                worker.emit(PageEvent::Failed);
                Outcome::Done
            }
            Err(_) => {
                tracing::error!("the page engine crashed; the message is shown as text");
                worker.emit(PageEvent::Failed);
                Outcome::Crashed
            }
        }
    }

    fn emit(&self, event: PageEvent) {
        // Nobody listens once the page is closed.
        self.events.unbounded_send(event).ok();
    }

    fn work(&mut self, received: &Receiver<Command>) -> Result<(), PageError> {
        let mut first = None;
        loop {
            let effort = self.engine.patience.begin(self.events);
            if let Some(command) = first.take() {
                self.take(command);
            }
            // Everything that waits is taken first, so that a burst of
            // resizes or pointer moves costs one drawing.
            loop {
                match received.try_recv() {
                    Ok(Command::Close) | Err(TryRecvError::Disconnected) => return Ok(()),
                    Ok(command) => self.take(command),
                    Err(TryRecvError::Empty) => break,
                }
            }
            self.lay_out()?;
            self.answer();
            let has_drawn = self.draw_next();
            if effort.was_given_up() {
                return Ok(());
            }
            drop(effort);
            if has_drawn {
                continue;
            }
            match received.recv() {
                Ok(Command::Close) | Err(_) => return Ok(()),
                Ok(command) => first = Some(command),
            }
        }
    }

    fn take(&mut self, command: Command) {
        match command {
            Command::Look(look) => self.next_look = Some(look),
            Command::Show(tiles) => {
                // Tiles out of sight are dropped by the receiver.
                self.drawn.retain(|index, _| tiles.contains(index));
                self.visible = tiles;
            }
            Command::Refresh => self.needs_layout = true,
            Command::Point(pointer) => self.point(pointer),
            Command::Copy => {
                if let Some(text) = self.page.as_ref().and_then(PageDocument::selected_text) {
                    self.emit(PageEvent::Copied(text));
                }
            }
            Command::Mark(marks) => {
                self.marks = marks;
                self.place_marks();
            }
            Command::Activate(mark) => {
                self.strong.mark = mark;
                self.revision += 1;
            }
            Command::Choose(place) => {
                self.strong.find = place;
                self.revision += 1;
            }
            Command::Focus(link) => {
                self.focused = link;
                if let Some(page) = &mut self.page {
                    page.focus_link(link);
                    self.revision += 1;
                }
            }
            Command::Ask(question) => self.questions.push(question),
            Command::Put(words) => {
                if let Some(page) = &mut self.page {
                    page.put(words.iter());
                    self.needs_layout = true;
                }
                self.put
                    .extend(words.into_iter().map(|words| (words.passage.id, words)));
            }
            Command::Restore => {
                self.put.clear();
                if let Some(page) = &mut self.page {
                    page.restore();
                    self.needs_layout = true;
                }
            }
            Command::Close => {}
        }
    }

    fn lay_out(&mut self) -> Result<(), PageError> {
        let refresh = std::mem::take(&mut self.needs_layout);
        match (self.next_look.take(), &mut self.page) {
            (Some(look), Some(page)) if page.can_resize_to(&look) => page.resize(look)?,
            (Some(look), _) => {
                let commands = self.commands.clone();
                let mut page = PageDocument::parse(&self.source, look, self.engine, commands)?;
                if !self.put.is_empty() {
                    page.put(self.put.values());
                    page.lay_out()?;
                }
                self.page = Some(page);
            }
            (None, Some(page)) if refresh => page.lay_out()?,
            _ => return Ok(()),
        }
        self.revision += 1;
        if let Some(page) = &mut self.page {
            if !self.search.is_empty() {
                page.find(&self.search);
            }
            if self.focused.is_some() {
                page.focus_link(self.focused);
            }
        }
        if let Some(page) = &self.page {
            self.emit(PageEvent::Layout {
                height: page.height(),
                is_designed: page.is_designed,
                blocked: page.blocked(),
            });
        }
        if !self.marks.is_empty() {
            self.place_marks();
        }
        Ok(())
    }

    /// Answers what was asked, once there is a page. Whoever asked may be gone.
    fn answer(&mut self) {
        let Some(page) = &mut self.page else {
            return;
        };
        for question in self.questions.drain(..) {
            match question {
                Question::Outline(answer) => {
                    answer.send(page.outline()).ok();
                }
                Question::Passages(answer) => {
                    answer.send(page.passages()).ok();
                }
                Question::Find(words, answer) => {
                    answer.send(page.find(&words)).ok();
                    self.search = words;
                    self.revision += 1;
                }
            }
        }
    }

    fn place_marks(&mut self) {
        if let Some(page) = &mut self.page {
            let places = page.mark(&self.marks);
            self.revision += 1;
            self.emit(PageEvent::Marked(places));
        }
    }

    /// Draws one tile that is out of date; false when there is none.
    fn draw_next(&mut self) -> bool {
        let Some(page) = &mut self.page else {
            return false;
        };
        let outdated = self
            .visible
            .clone()
            .find(|index| self.drawn.get(index) != Some(&self.revision));
        let Some(index) = outdated else {
            return false;
        };
        self.drawn.insert(index, self.revision);
        if let Some(tile) = page.draw(index, self.strong) {
            self.emit(PageEvent::Tile(tile));
        }
        true
    }
}
