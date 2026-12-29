//! Texts that belong together: the examples of one text for an approval.
//!
//! Whatever the examples of a text have between them is known from then on. So
//! mails that say different things must not become one text, and a sentence
//! that stood in a single mail must not slip in among a hundred others.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use letter_core::AlternativeKind;

use super::{mask::Masker, pictures, sentences::tells_outcome, texts::wordings};
use crate::model::{
    incident::{ServiceState, Topic},
    proposal::Example,
    text::TextPrint,
};

/// A text seen fewer times is listed and not ticked (5.5). What fewer examples
/// have, or lack, makes them another text.
pub(crate) const ENOUGH: usize = 3;
/// Share of the sentences that two versions of one text have in common.
const ALIKE_PERCENT: usize = 60;
/// Different texts under one subject that are compared with a new one.
const MOST_SEEDS: usize = 50;
/// Taking a rare sentence away may make another one rare.
const MOST_ROUNDS: usize = 20;

/// An example whose sentences are known in words.
pub(crate) struct Member<'a> {
    pub example: &'a Example,
    shapes: HashMap<u64, String>,
    /// The sentences that say how something ended.
    outcomes: BTreeSet<u64>,
    units: BTreeSet<Unit>,
}

/// One thing that the gate compares.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Unit {
    Sentence(AlternativeKind, u64),
    Picture(AlternativeKind, String, u32),
    Link(AlternativeKind, String),
    File(String),
}

/// What two mails must share to be versions of one text at all.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Frame {
    subject: String,
    parts: Vec<AlternativeKind>,
    state: Option<(Topic, bool)>,
    has_unclear_state: bool,
    outcomes: BTreeSet<u64>,
}

impl<'a> Member<'a> {
    /// `None` when the words do not lead to the stored prints, because the
    /// rules have changed since. Nobody can approve what cannot be shown.
    pub fn read(example: &'a Example, masker: &Masker) -> Option<Self> {
        let prints = &example.facts.prints;
        let mut shapes = HashMap::new();
        let mut outcomes = BTreeSet::new();
        for print in prints {
            let part = example.evidence.content.alternative(print.part)?;
            for (hash, sentence) in wordings(part, print, masker)? {
                if tells_outcome(&sentence.words) {
                    outcomes.insert(hash);
                }
                shapes.insert(hash, sentence.shape);
            }
        }
        let mut units = BTreeSet::new();
        for print in prints {
            let part = print.part;
            units.extend(print.sentences.iter().map(|it| Unit::Sentence(part, *it)));
            let shown = pictures::shown(print).into_iter();
            units.extend(shown.map(|(mask, count)| Unit::Picture(part, mask, count)));
            let links = print.link_domains.iter().cloned();
            units.extend(links.map(|domain| Unit::Link(part, domain)));
            units.extend(print.file_types.iter().cloned().map(Unit::File));
        }
        Some(Self {
            example,
            shapes,
            outcomes,
            units,
        })
    }

    pub fn prints(&self) -> &'a [TextPrint] {
        &self.example.facts.prints
    }

    /// The sentence as it reads with signs for what may change.
    pub fn shape(&self, sentence: u64) -> &str {
        self.shapes.get(&sentence).map_or("", String::as_str)
    }

    fn frame(&self) -> Frame {
        let state = self.example.facts.state.as_ref();
        let prints = self.prints();
        Frame {
            subject: prints
                .first()
                .map(|print| print.subject_mask.clone())
                .unwrap_or_default(),
            parts: prints.iter().map(|print| print.part).collect(),
            state: state.map(|it| (it.topic, it.state == ServiceState::Trouble)),
            has_unclear_state: self.example.facts.has_unclear_state,
            outcomes: self.outcomes.clone(),
        }
    }

    fn is_like(&self, other: &Self) -> bool {
        if self.units == other.units {
            return true;
        }
        let sentences = |member: &Self| {
            let units = member.units.iter();
            units.filter(|it| matches!(it, Unit::Sentence(..))).count()
        };
        let shared = self.units.intersection(&other.units);
        let shared = shared.filter(|it| matches!(it, Unit::Sentence(..))).count();
        let longer = sentences(self).max(sentences(other));
        shared > 0 && shared * 100 >= longer * ALIKE_PERCENT
    }
}

/// Divides examples into texts. The order within a text stays.
pub(crate) fn families(members: Vec<Member>) -> Vec<Vec<Member>> {
    let mut frames: BTreeMap<Frame, Vec<Member>> = BTreeMap::new();
    for member in members {
        frames.entry(member.frame()).or_default().push(member);
    }
    frames
        .into_values()
        .flat_map(alike)
        .flat_map(without_rare)
        .collect()
}

/// A subject alone does not make a text: "Notice about your service" has many
/// bodies.
fn alike(members: Vec<Member>) -> Vec<Vec<Member>> {
    let mut groups: Vec<Vec<Member>> = Vec::new();
    for member in members {
        let is_like =
            |group: &&mut Vec<Member>| group.first().is_some_and(|it| it.is_like(&member));
        match groups.iter_mut().take(MOST_SEEDS).find(is_like) {
            Some(group) => group.push(member),
            None => groups.push(vec![member]),
        }
    }
    groups
}

/// Takes out the examples that have, or lack, what hardly any other has or
/// lacks. Each of their wordings is a text of its own.
fn without_rare(mut members: Vec<Member>) -> Vec<Vec<Member>> {
    let mut others = Vec::new();
    for round in 0.. {
        let (kept, rare) = if round < MOST_ROUNDS {
            divided(members)
        } else {
            (Vec::new(), members)
        };
        let is_settled = rare.is_empty();
        others.extend(rare);
        members = kept;
        if is_settled || members.is_empty() {
            break;
        }
    }
    let mut texts = Vec::new();
    if !members.is_empty() {
        texts.push(members);
    }
    let mut exact: BTreeMap<BTreeSet<Unit>, Vec<Member>> = BTreeMap::new();
    for member in others {
        exact.entry(member.units.clone()).or_default().push(member);
    }
    texts.extend(exact.into_values());
    texts
}

fn divided(members: Vec<Member>) -> (Vec<Member>, Vec<Member>) {
    let mut counts: HashMap<&Unit, usize> = HashMap::new();
    for unit in members.iter().flat_map(|member| &member.units) {
        *counts.entry(unit).or_default() += 1;
    }
    let mut hardly_there = BTreeSet::new();
    let mut hardly_missing = BTreeSet::new();
    for (unit, present) in counts {
        let missing = members.len() - present;
        if missing == 0 {
            continue;
        }
        if present < ENOUGH && present <= missing {
            hardly_there.insert(unit.clone());
        } else if missing < ENOUGH && !matches!(unit, Unit::Link(..) | Unit::File(_)) {
            hardly_missing.insert(unit.clone());
        }
    }
    members.into_iter().partition(|member| {
        hardly_there.is_disjoint(&member.units) && hardly_missing.is_subset(&member.units)
    })
}
