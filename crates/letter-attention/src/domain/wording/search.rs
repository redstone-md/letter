//! Tries the steps of a pattern on a part of a text.

use regex_syntax::hir::Look;

use super::{
    lists::{Languages, List},
    program::{Program, Step},
    text::{Part, is_word},
};

/// Every match of a pattern, from left to right. Each step is tried once at each
/// place, whatever way leads there, so the time is linear in the text.
pub(super) struct Search<'p> {
    program: &'p Program,
    part: Part<'p>,
    languages: Languages,
    /// The places where a match may begin, the last one first.
    beginnings: Vec<usize>,
    /// What is still to be tried, kept here so that its memory serves every place.
    open: Vec<Open>,
    /// The groups of the match so far.
    places: Vec<Option<usize>>,
    tried: Tried,
}

/// A step that is still to be tried at a place, or a group to be set back.
enum Open {
    Try(usize, usize),
    Restore(usize, Option<usize>),
}

impl<'p> Search<'p> {
    pub fn new(program: &'p Program, part: Part<'p>, languages: Languages) -> Self {
        Self {
            program,
            part,
            languages,
            beginnings: beginnings(program, part),
            open: Vec::new(),
            places: vec![None; program.places()],
            tried: Tried::new(program.steps.len(), part),
        }
    }

    pub fn keep_beginnings(&mut self, mut may_begin: impl FnMut(usize) -> bool) {
        let mut kept: Vec<_> = self.beginnings.drain(..).rev().collect();
        kept.retain(|at| may_begin(*at));
        kept.reverse();
        self.beginnings = kept;
    }

    /// Whether a match begins here. Its groups are then in `places`.
    fn is_beginning(&mut self, at: usize) -> bool {
        self.places.fill(None);
        self.open.clear();
        self.open.push(Open::Try(self.program.first, at));
        while let Some(next) = self.open.pop() {
            let (step, at) = match next {
                Open::Try(step, at) => (step, at),
                Open::Restore(place, before) => {
                    self.places[place] = before;
                    continue;
                }
            };
            if !self.tried.is_first(step, at) {
                continue;
            }
            match &self.program.steps[step] {
                Step::Sign(signs, next) => {
                    if let Some(sign) = self.part.sign_at(at).filter(|sign| signs.contain(*sign)) {
                        self.open.push(Open::Try(*next, at + sign.len_utf8()));
                    }
                }
                Step::Word(list, next) => {
                    let from = self.open.len();
                    let then = |end| self.open.push(Open::Try(*next, end));
                    for_each_end(self.part, *list, self.languages, at, then);
                    self.open[from..].reverse();
                }
                Step::Look(look, next) => {
                    if self.is_there(*look, at) {
                        self.open.push(Open::Try(*next, at));
                    }
                }
                Step::Ways(ways) => {
                    self.open
                        .extend(ways.iter().rev().map(|next| Open::Try(*next, at)));
                }
                Step::Save(place, next) => {
                    self.open.push(Open::Restore(*place, self.places[*place]));
                    self.places[*place] = Some(at);
                    self.open.push(Open::Try(*next, at));
                }
                Step::Done => return true,
            }
        }
        false
    }

    fn is_there(&self, look: Look, at: usize) -> bool {
        match look {
            Look::Start => at == self.part.start(),
            Look::End => at == self.part.end(),
            Look::StartLF => self.part.is_line_start(at),
            Look::EndLF => self.part.is_line_end(at),
            Look::WordUnicode => self.part.is_word_edge(at),
            _ => unreachable!("no phrase looks for it"),
        }
    }
}

impl Iterator for Search<'_> {
    type Item = Vec<Option<usize>>;

    fn next(&mut self) -> Option<Self::Item> {
        while let Some(at) = self.beginnings.pop() {
            if !self.is_beginning(at) {
                continue;
            }
            if let Some(end) = self.places[1] {
                self.tried.forget_from(end);
                while self.beginnings.last().is_some_and(|next| *next < end) {
                    self.beginnings.pop();
                }
            }
            return Some(self.places.clone());
        }
        None
    }
}

/// The ends of the words of a list that begin here, the preferred one first.
fn for_each_end(
    part: Part<'_>,
    list: List,
    languages: Languages,
    at: usize,
    mut then: impl FnMut(usize),
) {
    let hits = part.part(at..part.end()).hits(list);
    let hits = hits.take_while(|hit| hit.start == at);
    for hit in hits.filter(|hit| hit.languages & languages != 0) {
        if hit.has_ending {
            let rest = part.part(hit.end..part.end()).as_str();
            let length = rest.find(|sign| !is_word(sign)).unwrap_or(rest.len());
            let ends = rest[..length].char_indices().rev();
            then(hit.end + length);
            ends.for_each(|(end, _)| then(hit.end + end));
        } else {
            then(hit.end);
        }
    }
}

fn beginnings(program: &Program, part: Part<'_>) -> Vec<usize> {
    let known = &program.beginnings;
    if known.is_anchored {
        return vec![part.start()];
    }
    let mut places = Vec::with_capacity(64);
    if known.has_signs() {
        let signs = part.as_str().char_indices();
        let signs = signs.filter(|(_, sign)| known.may_be(*sign));
        places.extend(signs.map(|(at, _)| part.start() + at));
    }
    for list in &known.lists {
        places.extend(part.hits(*list).map(|hit| hit.start));
    }
    places.sort_unstable_by(|one, other| other.cmp(one));
    places.dedup();
    places
}

/// The steps that were tried at each place.
struct Tried {
    start: usize,
    /// Bytes of the part.
    length: usize,
    /// So many numbers of 64 bits hold the steps of one place.
    width: usize,
    /// Empty until the first step.
    seen: Vec<u64>,
    /// Behind this place nothing was tried.
    last: usize,
}

impl Tried {
    fn new(steps: usize, part: Part<'_>) -> Self {
        Self {
            start: part.start(),
            length: part.end() - part.start(),
            width: steps.div_ceil(64),
            seen: Vec::new(),
            last: 0,
        }
    }

    fn is_first(&mut self, step: usize, at: usize) -> bool {
        if self.seen.is_empty() {
            self.seen = vec![0; (self.length + 1) * self.width];
        }
        let place = at - self.start;
        self.last = self.last.max(place);
        let (seen, bit) = (
            &mut self.seen[place * self.width + step / 64],
            1 << (step % 64),
        );
        let is_first = *seen & bit == 0;
        *seen |= bit;
        is_first
    }

    /// After a match some ways were left open.
    fn forget_from(&mut self, at: usize) {
        let place = at - self.start;
        if place <= self.last {
            self.seen[place * self.width..(self.last + 1) * self.width].fill(0);
        }
    }
}
