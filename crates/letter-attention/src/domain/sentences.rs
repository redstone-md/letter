//! Which sentences an approved text must and may have.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::LazyLock,
};

use super::{expression::Expression, families::Member, pictures};
use crate::model::{approval::ApprovedPart, proposal::ProposedSentence, text::TextPrint};

/// How something ended, in every language Letter knows.
static OUTCOME: LazyLock<Expression> = LazyLock::new(|| {
    let lists: BTreeMap<String, Vec<String>> =
        toml::from_str(include_str!("sentences/outcomes.toml"))
            .expect("the word lists are part of the program");
    let words: Vec<String> = lists.into_values().flatten().collect();
    Expression::new(&format!(r"(?i)\b(?:{})", words.join("|"))).expect("constant pattern")
});

pub(crate) fn tells_outcome(words: &str) -> bool {
    OUTCOME.is_match(words)
}

/// The bounds that the examples of one text draw, one pair for each displayed
/// alternative.
pub(crate) fn bounds(family: &[Member]) -> Vec<ApprovedPart> {
    let Some(first) = family.first() else {
        return Vec::new();
    };
    let kinds = first.prints().iter().map(|print| print.part);
    kinds
        .map(|part| {
            let same = |print: &&TextPrint| print.part == part;
            let prints = family.iter().filter_map(|it| it.prints().iter().find(same));
            let prints: Vec<_> = prints.collect();
            let sentences = Bounds::of(prints.iter().map(|it| it.sentences.clone()));
            let shown = Bounds::of(prints.iter().map(|it| pictures::shown(it)));
            let links = Bounds::of(prints.iter().map(|it| it.link_domains.clone()));
            let mut repeated = BTreeMap::new();
            for (sentence, count) in prints.iter().flat_map(|it| &it.repeated) {
                let most = repeated.entry(*sentence).or_insert(*count);
                *most = (*most).max(*count);
            }
            ApprovedPart {
                part,
                repeated: repeated.into_iter().collect(),
                required: sentences.required,
                known: sentences.known,
                required_pictures: shown.required,
                known_pictures: shown.known,
                link_domains: links.known,
            }
        })
        .collect()
}

/// What all of the lists have, and what any of them has, sorted.
struct Bounds<T> {
    required: Vec<T>,
    known: Vec<T>,
}

impl<T: Ord + Clone> Bounds<T> {
    fn of(lists: impl Iterator<Item = Vec<T>>) -> Self {
        let mut required: Option<BTreeSet<T>> = None;
        let mut known = BTreeSet::new();
        for list in lists {
            let list = BTreeSet::from_iter(list);
            known.extend(list.iter().cloned());
            required = Some(match required {
                Some(kept) => kept.intersection(&list).cloned().collect(),
                None => list,
            });
        }
        Self {
            required: required.unwrap_or_default().into_iter().collect(),
            known: known.into_iter().collect(),
        }
    }
}

/// The same bounds for the screen, in the order of the newest example.
pub(crate) fn proposed(family: &[Member], parts: &[ApprovedPart]) -> Vec<ProposedSentence> {
    let mut sentences: Vec<ProposedSentence> = Vec::new();
    let mut places: HashMap<u64, usize> = HashMap::new();
    for member in family {
        let of_member = member.prints().iter().flat_map(|print| &print.sentences);
        let mut counted = BTreeSet::new();
        for hash in of_member.filter(|hash| counted.insert(**hash)) {
            let place = *places.entry(*hash).or_insert_with(|| {
                sentences.push(ProposedSentence {
                    hash: *hash,
                    words: member.shape(*hash).to_owned(),
                    is_required: parts
                        .iter()
                        .any(|part| part.required.binary_search(hash).is_ok()),
                    missing_in: u32::try_from(family.len()).unwrap_or(u32::MAX),
                });
                sentences.len() - 1
            });
            if let Some(sentence) = sentences.get_mut(place) {
                sentence.missing_in = sentence.missing_in.saturating_sub(1);
            }
        }
    }
    sentences
}
