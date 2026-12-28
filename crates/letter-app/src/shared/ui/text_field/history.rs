use std::{ops::Range, time::Duration};

use super::buffer::EditBuffer;

/// After a pause the next letter begins a step of its own.
const PAUSE: Duration = Duration::from_millis(1500);
const STEPS: usize = 1000;
/// Large texts that were pasted again and again are not kept for ever.
const BYTES: usize = 8 * 1024 * 1024;

/// Where a change came from. Only letters that are typed or erased one by one
/// are taken back together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Origin {
    Typed,
    Erased,
    /// Pasted, cut, or made by a command.
    Whole,
}

struct Step {
    at: usize,
    removed: String,
    inserted: String,
    /// The selection before it, its fixed end first.
    selection: (usize, usize),
    origin: Origin,
}

/// What was written, word by word. A password field has none: what was erased
/// there is gone.
#[derive(Default)]
pub(super) struct History {
    done: Vec<Step>,
    undone: Vec<Step>,
    /// When the newest step grew. `None` once the cursor was moved.
    grew_at: Option<Duration>,
}

impl History {
    /// Notes a change before it is made. `now` counts from any fixed moment.
    pub fn note(
        &mut self,
        buffer: &EditBuffer,
        range: &Range<usize>,
        text: &str,
        origin: Origin,
        now: Duration,
    ) {
        let step = Step {
            at: range.start,
            removed: buffer.text()[range.clone()].to_owned(),
            inserted: text.to_owned(),
            selection: buffer.ends(),
            origin,
        };
        if step.removed == step.inserted {
            return;
        }
        self.undone.clear();
        let grew_at = self.grew_at.replace(now);
        let last = grew_at.and_then(|at| Some((at, self.done.last_mut()?)));
        let last = last.filter(|(at, last)| last.takes(&step, now < *at + PAUSE));
        if let Some((_, last)) = last {
            last.absorb(step);
            // A composition that was given up leaves nothing behind.
            if last.removed == last.inserted {
                self.done.pop();
            }
            return;
        }
        self.done.push(step);
        self.forget_oldest();
    }

    /// The next letter begins a new step.
    pub fn pause(&mut self) {
        self.grew_at = None;
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Nothing was written that could be taken back or written again.
    pub fn is_empty(&self) -> bool {
        self.done.is_empty() && self.undone.is_empty()
    }

    /// Whether there was something to take back.
    pub fn undo(&mut self, buffer: &mut EditBuffer) -> bool {
        self.pause();
        let Some(step) = self.done.pop() else {
            return false;
        };
        buffer.replace(step.at..step.at + step.inserted.len(), &step.removed);
        buffer.select(step.selection.0, step.selection.1);
        self.undone.push(step);
        true
    }

    pub fn redo(&mut self, buffer: &mut EditBuffer) -> bool {
        self.pause();
        let Some(step) = self.undone.pop() else {
            return false;
        };
        buffer.replace(step.at..step.at + step.removed.len(), &step.inserted);
        self.done.push(step);
        true
    }

    fn forget_oldest(&mut self) {
        let mut bytes = 0;
        let kept = self.done.iter().rev().take(STEPS).take_while(|step| {
            bytes += step.removed.len() + step.inserted.len();
            bytes <= BYTES
        });
        // The last change can always be taken back, however large it is.
        let kept = kept.count().max(1);
        self.done.drain(..self.done.len() - kept);
    }
}

impl Step {
    fn end(&self) -> usize {
        self.at + self.inserted.len()
    }

    /// Whether `next` belongs to the same word.
    fn takes(&self, next: &Self, is_soon: bool) -> bool {
        if self.origin != next.origin || next.origin == Origin::Whole {
            return false;
        }
        if next.origin == Origin::Erased {
            let boundary = if next.at == self.at {
                self.removed.ends_with(char::is_whitespace)
            } else if next.at + next.removed.len() == self.at {
                self.removed.starts_with(char::is_whitespace)
            } else {
                return false;
            };
            return is_soon && !(boundary && begins_word(&next.removed));
        }
        if !next.removed.is_empty() {
            // An input method replaces what it wrote a moment ago.
            return next.at >= self.at && next.at + next.removed.len() == self.end();
        }
        let boundary = self.inserted.ends_with(char::is_whitespace);
        is_soon && next.at == self.end() && !(boundary && begins_word(&next.inserted))
    }

    fn absorb(&mut self, next: Self) {
        if next.origin == Origin::Typed {
            self.inserted.truncate(next.at - self.at);
            self.inserted.push_str(&next.inserted);
        } else if next.at == self.at {
            self.removed.push_str(&next.removed);
        } else {
            self.at = next.at;
            self.removed.insert_str(0, &next.removed);
        }
    }
}

fn begins_word(text: &str) -> bool {
    text.starts_with(|letter: char| !letter.is_whitespace())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Desk {
        buffer: EditBuffer,
        history: History,
        now: Duration,
    }

    impl Desk {
        fn new() -> Self {
            Self {
                buffer: EditBuffer::default(),
                history: History::default(),
                now: Duration::ZERO,
            }
        }

        fn change(&mut self, range: Range<usize>, text: &str, origin: Origin) {
            self.now += Duration::from_millis(100);
            self.history
                .note(&self.buffer, &range, text, origin, self.now);
            self.buffer.replace(range, text);
        }

        fn write(&mut self, text: &str) {
            for letter in text.chars() {
                let end = self.buffer.cursor();
                self.change(end..end, &letter.to_string(), Origin::Typed);
            }
        }

        fn undone(&mut self) -> &str {
            self.history.undo(&mut self.buffer);
            self.buffer.text()
        }
    }

    #[test]
    fn words_are_taken_back_one_by_one() {
        let mut desk = Desk::new();
        desk.write("Добрый день, ");
        desk.now += PAUSE;
        desk.write("Ян");
        desk.change(0..0, "PS ", Origin::Whole);

        assert_eq!(desk.undone(), "Добрый день, Ян");
        assert_eq!(desk.undone(), "Добрый день, ");
        assert_eq!(desk.undone(), "Добрый ");
        assert_eq!(desk.undone(), "");
        assert!(!desk.history.undo(&mut desk.buffer));

        for _ in 0..3 {
            assert!(desk.history.redo(&mut desk.buffer));
        }
        assert_eq!(desk.buffer.text(), "Добрый день, Ян");
        desk.write("!");
        assert!(!desk.history.redo(&mut desk.buffer));
    }

    #[test]
    fn erased_words_and_compositions_come_back_whole() {
        let mut desk = Desk::new();
        desk.change(0..0, "one two", Origin::Whole);
        for end in (3..7).rev() {
            desk.change(end..end + 1, "", Origin::Erased);
        }
        assert_eq!(desk.buffer.text(), "one");
        // An input method writes, writes again and settles.
        desk.change(3..3, "ni", Origin::Typed);
        desk.change(3..5, "你", Origin::Typed);
        assert_eq!(desk.undone(), "one");
        assert_eq!(desk.undone(), "one two");
        assert_eq!(desk.undone(), "");
    }
}
