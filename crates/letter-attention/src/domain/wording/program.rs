//! A pattern as a list of steps.

use regex_syntax::{
    Error,
    hir::{Class, Hir, HirKind, Look},
};

use super::lists::{END, List};

#[derive(Debug)]
pub(super) enum Step {
    Sign(Signs, usize),
    Word(List, usize),
    Look(Look, usize),
    /// The ways to go on, the preferred one first.
    Ways(Vec<usize>),
    Save(usize, usize),
    Done,
}

/// A class of signs.
#[derive(Debug, Clone, Default)]
pub(super) struct Signs {
    /// One bit for each sign of ASCII.
    ascii: u128,
    others: Vec<(char, char)>,
}

impl Signs {
    fn add(&mut self, from: char, until: char) {
        for sign in ('\0'..='\u{7f}').filter(|sign| (from..=until).contains(sign)) {
            self.ascii |= 1 << sign as u32;
        }
        if until > '\u{7f}' {
            self.others.push((from, until));
        }
    }

    pub fn contain(&self, sign: char) -> bool {
        if sign.is_ascii() {
            return is_in(self.ascii, sign);
        }
        let next = self.others.partition_point(|(_, until)| *until < sign);
        self.others.get(next).is_some_and(|(from, _)| *from <= sign)
    }
}

fn is_in(ascii: u128, sign: char) -> bool {
    ascii >> sign as u32 & 1 == 1
}

/// Where a match may begin.
#[derive(Debug, Default)]
pub(super) struct Beginnings {
    /// One bit for each sign of ASCII.
    pub ascii: u128,
    pub others: Vec<Signs>,
    pub lists: Vec<List>,
    /// Only at the start of the text.
    pub is_anchored: bool,
}

impl Beginnings {
    pub fn has_signs(&self) -> bool {
        self.ascii != 0 || !self.others.is_empty()
    }

    pub fn may_be(&self, sign: char) -> bool {
        if sign.is_ascii() {
            return is_in(self.ascii, sign);
        }
        self.others.iter().any(|signs| signs.contain(sign))
    }
}

#[derive(Debug)]
pub(super) struct Program {
    pub steps: Vec<Step>,
    pub first: usize,
    pub beginnings: Beginnings,
    groups: Vec<Option<String>>,
}

impl Program {
    pub fn new(pattern: &str) -> Result<Self, Box<Error>> {
        let pattern = regex_syntax::parse(pattern).map_err(Box::new)?;
        let mut program = Self {
            steps: vec![Step::Done],
            first: 0,
            beginnings: Beginnings::default(),
            groups: vec![None],
        };
        let end = program.push(Step::Save(1, 0));
        let first = program.add(&pattern, end);
        program.first = program.push(Step::Save(0, first));
        let is_anchored = pattern.properties().look_set_prefix().contains(Look::Start);
        program.beginnings.is_anchored = is_anchored;
        program.look_for_beginnings();
        Ok(program)
    }

    pub fn group(&self, name: &str) -> Option<usize> {
        let is_it = |group: &Option<String>| group.as_deref() == Some(name);
        self.groups.iter().position(is_it)
    }

    pub fn places(&self) -> usize {
        2 * self.groups.len()
    }

    fn push(&mut self, step: Step) -> usize {
        self.steps.push(step);
        self.steps.len() - 1
    }

    /// Adds the steps of a pattern before the step that follows it, and returns
    /// the first of them.
    fn add(&mut self, pattern: &Hir, next: usize) -> usize {
        match pattern.kind() {
            HirKind::Empty => next,
            HirKind::Literal(literal) => {
                let text = std::str::from_utf8(&literal.0).expect("patterns are text");
                text.chars().rev().fold(next, |next, sign| {
                    if sign == END {
                        return next;
                    }
                    if let Some(list) = List::from_sign(sign) {
                        return self.push(Step::Word(list, next));
                    }
                    let mut signs = Signs::default();
                    signs.add(sign, sign);
                    self.push(Step::Sign(signs, next))
                })
            }
            HirKind::Class(class) => {
                let mut signs = Signs::default();
                match class {
                    Class::Unicode(class) => {
                        class.iter().for_each(|it| signs.add(it.start(), it.end()));
                    }
                    Class::Bytes(class) => {
                        class
                            .iter()
                            .for_each(|it| signs.add(it.start().into(), it.end().into()));
                    }
                }
                self.push(Step::Sign(signs, next))
            }
            HirKind::Look(look) => self.push(Step::Look(*look, next)),
            HirKind::Capture(group) => {
                let index = group.index as usize;
                self.groups.resize(self.groups.len().max(index + 1), None);
                self.groups[index] = group.name.as_deref().map(str::to_owned);
                let end = self.push(Step::Save(2 * index + 1, next));
                let first = self.add(&group.sub, end);
                self.push(Step::Save(2 * index, first))
            }
            HirKind::Concat(parts) => parts.iter().rev().fold(next, |next, it| self.add(it, next)),
            HirKind::Alternation(ways) => {
                let ways = ways.iter().map(|way| self.add(way, next)).collect();
                self.push(Step::Ways(ways))
            }
            HirKind::Repetition(times) => {
                let ways = |again, next| {
                    Step::Ways(if times.greedy {
                        vec![again, next]
                    } else {
                        vec![next, again]
                    })
                };
                let mut entry = next;
                if let Some(most) = times.max {
                    for _ in times.min..most {
                        let again = self.add(&times.sub, entry);
                        entry = self.push(ways(again, next));
                    }
                } else {
                    entry = self.push(Step::Done);
                    let again = self.add(&times.sub, entry);
                    self.steps[entry] = ways(again, next);
                }
                (0..times.min).fold(entry, |next, _| self.add(&times.sub, next))
            }
        }
    }

    fn look_for_beginnings(&mut self) {
        let (mut open, mut seen) = (vec![self.first], vec![false; self.steps.len()]);
        while let Some(at) = open.pop() {
            if std::mem::replace(&mut seen[at], true) {
                continue;
            }
            match &self.steps[at] {
                Step::Sign(signs, _) => {
                    self.beginnings.ascii |= signs.ascii;
                    if !signs.others.is_empty() {
                        self.beginnings.others.push(signs.clone());
                    }
                }
                Step::Word(list, _) => self.beginnings.lists.push(*list),
                Step::Look(_, next) | Step::Save(_, next) => open.push(*next),
                Step::Ways(ways) => open.extend(ways),
                Step::Done => unreachable!("a phrase is never empty"),
            }
        }
    }
}
