//! Letters act at once, so two accidents are caught before they reach a
//! binding: a key held down, and words typed without a field.

use std::{
    rc::Rc,
    time::{Duration, Instant},
};

use super::{
    letters::{LETTERS, Letter, different, is_word, letter, sign},
    stray_keys::StrayKeys,
};
use crate::session::Standpoint;

/// Keys that only move, and may go on while they are down. Of every other one a
/// press is one action.
const REPEATING: [&str; 11] = [
    "j", "k", "up", "down", "left", "right", "pageup", "pagedown", "home", "end", "tab",
];
/// Tapping J four times is no word.
const DIFFERENT: usize = 3;
pub(super) const BURST: Duration = Duration::from_millis(400);
/// People who type slowly. Nobody decides about four mails so fast in four
/// different ways.
const PACE: Duration = Duration::from_millis(250);
/// Assumed between two letters when the program was too busy to tell.
const USUAL: Duration = Duration::from_millis(100);
/// Known words go on after a pause between two of them.
const NEXT_WORD: Duration = Duration::from_millis(700);
/// So long Enter still belongs to the words, and deletes nothing.
const AFTERWARDS: Duration = Duration::from_secs(3);

/// What should happen to a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict<S = Rc<Standpoint>> {
    Pass,
    /// It is still held down from before, or ends words.
    Stop,
    /// It belongs to words.
    Typed(Words<S>),
    /// Enter behind words, which looks for them.
    Search(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Words<S = Rc<Standpoint>> {
    pub text: String,
    /// How things stood before the first letter, and when that came.
    pub since: S,
    pub began: Instant,
    /// So many letters stand in a field that one of the first ones opened.
    pub written: usize,
}

/// Follows the letters that are pressed outside of a field. `S` is how things
/// stood before a letter.
pub struct KeyGuard<S = Rc<Standpoint>> {
    /// The key that is down. X11 does not mark repeated presses.
    held: Option<String>,
    /// It went down in a field, where it writes as often as it likes.
    is_held_in_field: bool,
    letters: Vec<Letter<S>>,
    /// The letters are known to be words until a pause.
    is_typing: bool,
    /// The last words, and when their last letter came.
    typed: Option<(String, Instant)>,
    /// The key that is judged now has been waiting for the program.
    pub is_late: bool,
    /// The program itself presses keys.
    pub is_correcting: bool,
    pub stray: StrayKeys,
}

impl<S> Default for KeyGuard<S> {
    fn default() -> Self {
        Self {
            held: None,
            is_held_in_field: false,
            letters: Vec::new(),
            is_typing: false,
            typed: None,
            is_late: false,
            is_correcting: false,
            stray: StrayKeys::default(),
        }
    }
}

impl<S: Clone> KeyGuard<S> {
    pub fn press(&mut self, key: &str, text: Option<&str>, at: Instant, before: S) -> Verdict<S> {
        if self.held.as_deref() == Some(key) {
            let is_once = !REPEATING.contains(&key);
            return if is_once || self.is_typing {
                Verdict::Stop
            } else {
                Verdict::Pass
            };
        }
        self.held = Some(key.to_owned());
        self.is_held_in_field = false;
        self.forget_old_letters(at);
        let is_begun = !self.letters.is_empty();
        let sign = sign(key, text).filter(|_| is_begun);
        let Some(text) = letter(key, text).or(sign) else {
            return self.end_word(key, at);
        };
        self.add(text, at, before, false);
        self.is_typing = self.is_typing || self.find_word();
        if self.is_typing {
            self.take_words(at)
        } else {
            Verdict::Pass
        }
    }

    /// A key in a field writes there. R opens an answer, and does not write in
    /// it; neither does the word that began with it.
    pub fn press_in_field(&mut self, key: &str, text: Option<&str>, at: Instant) -> Verdict<S> {
        if self.held.as_deref() == Some(key) {
            let is_from_before = !self.is_held_in_field;
            return if is_from_before {
                Verdict::Stop
            } else {
                Verdict::Pass
            };
        }
        self.held = Some(key.to_owned());
        self.is_held_in_field = true;
        self.forget_old_letters(at);
        let text = letter(key, text).or_else(|| sign(key, text));
        let text = text.filter(|_| !self.letters.is_empty());
        let before = self.letters.first().map(|it| it.before.clone());
        let Some((text, before)) = text.zip(before) else {
            self.forget_letters();
            return Verdict::Pass;
        };
        self.add(text, at, before, true);
        if self.is_typing || self.is_in_rhythm() {
            // The key itself is stopped and writes nothing.
            self.letters.last_mut().expect("it was added").is_written = false;
            self.is_typing = true;
            self.is_held_in_field = false;
            return self.take_words(at);
        }
        Verdict::Pass
    }

    fn forget_old_letters(&mut self, at: Instant) {
        let pause = if self.is_typing { NEXT_WORD } else { BURST };
        if self.gap_before(at) > pause {
            self.forget_letters();
        }
    }

    /// How long after the last letter a key was pressed.
    fn gap_before(&self, at: Instant) -> Duration {
        let last = self.letters.last();
        let gap = last.map_or(Duration::ZERO, |last| at.duration_since(last.at));
        if self.is_late { gap.min(USUAL) } else { gap }
    }

    /// Keys that go on with no word.
    fn end_word(&mut self, key: &str, at: Instant) -> Verdict<S> {
        self.forget_letters();
        let typed = self.typed.take();
        let typed = typed.filter(|(_, last)| at.duration_since(*last) <= AFTERWARDS);
        match (typed, key) {
            (Some((text, _)), "enter") => Verdict::Search(text),
            (Some(typed), "backspace" | "delete") => {
                self.typed = Some(typed);
                Verdict::Stop
            }
            _ => Verdict::Pass,
        }
    }

    /// Whether the last letters are a word. Earlier ones were commands and are
    /// let go.
    fn find_word(&mut self) -> bool {
        let mut age = Duration::ZERO;
        let mut quick = self.letters.len();
        for (index, letter) in self.letters.iter().enumerate().rev() {
            if age > BURST {
                break;
            }
            quick = index;
            age += letter.gap;
        }
        let gaps = self.letters.iter().skip(1);
        let steady = gaps.rev().position(|letter| letter.gap > PACE);
        let steady = steady.map_or(0, |back| self.letters.len() - 1 - back);
        let is_quick_word = is_word(&self.letters[quick..], DIFFERENT);
        // Words have a K now and then, and next to never a J.
        let count = |moves: &[&str]| {
            let letters = self.letters[steady..].iter();
            different(letters.filter(|it| !moves.contains(&it.text.as_str())))
        };
        let is_steady_word =
            count(&["j", "о"]) >= LETTERS && count(&["j", "о", "k", "л"]) >= DIFFERENT;
        let start = match (is_quick_word, is_steady_word) {
            (_, true) => steady,
            (true, false) => quick,
            (false, false) => return false,
        };
        self.letters.drain(..start);
        true
    }

    /// Whether a word goes on in the field that its first letters opened.
    /// Whoever means the field waits a moment before writing in it.
    fn is_in_rhythm(&self) -> bool {
        let Some(first) = self.letters.iter().position(|letter| letter.is_written) else {
            return false;
        };
        let Some((step, rest)) = self.letters[first..].split_first() else {
            return false;
        };
        let count = u32::try_from(rest.len()).unwrap_or(u32::MAX).max(1);
        let usual = rest.iter().map(|letter| letter.gap).sum::<Duration>() / count;
        is_word(&self.letters, DIFFERENT)
            && self.letters.iter().skip(1).all(|it| it.gap <= PACE)
            && (step.is_late || step.gap * 2 <= usual * 3)
    }

    fn add(&mut self, text: &str, at: Instant, before: S, is_written: bool) {
        self.letters.push(Letter {
            text: text.to_owned(),
            at,
            gap: self.gap_before(at),
            is_late: self.is_late,
            before,
            is_written,
        });
    }

    fn take_words(&mut self, at: Instant) -> Verdict<S> {
        let text: String = self.letters.iter().map(|it| it.text.as_str()).collect();
        let text = text.trim().to_owned();
        self.typed = Some((text.clone(), at));
        let Some(first) = self.letters.first() else {
            return Verdict::Pass;
        };
        let words = Words {
            text,
            since: first.before.clone(),
            began: first.at,
            written: self.letters.iter().filter(|it| it.is_written).count(),
        };
        // They are taken out once.
        for letter in &mut self.letters {
            letter.is_written = false;
        }
        Verdict::Typed(words)
    }

    /// Whether the key of this moment was a letter that acts, and might begin a
    /// word.
    pub fn has_letter_at(&self, at: Instant) -> bool {
        self.letters.last().is_some_and(|letter| letter.at == at)
    }

    fn forget_letters(&mut self) {
        self.letters.clear();
        self.is_typing = false;
    }

    /// A letter that may belong to a password must not act, and is held until
    /// it comes up. True when it is one.
    pub fn is_stray(
        &mut self,
        key: &str,
        is_on_accounts: bool,
        is_after_go: bool,
        at: Instant,
    ) -> bool {
        let is_stopped = if is_on_accounts {
            self.typed = None;
            self.forget_letters();
            self.stray.stops(key, is_after_go, at)
        } else {
            self.stray.goes_on(at)
        };
        if is_stopped {
            self.held = Some(key.to_owned());
            self.is_held_in_field = false;
        }
        is_stopped
    }

    /// Only its own release counts: fast typing presses the next key first.
    pub fn release(&mut self, key: &str) {
        if self.held.as_deref() == Some(key) {
            self.held = None;
        }
    }

    pub fn forget(&mut self) {
        self.held = None;
        self.typed = None;
        self.forget_letters();
    }
}

#[cfg(test)]
mod tests;
