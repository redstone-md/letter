//! Whether a mail stays within what the examples of an approved text had.

use std::collections::{HashMap, HashSet};

use crate::{
    domain::pictures,
    model::{
        approval::{ApprovedPart, ApprovedText, Proven},
        facts::Facts,
        text::TextPrint,
    },
};

/// A list may have a few lines more than any example. With more than twice as
/// many, the length is the news: sixty servers failed and not one.
const MORE_TIMES: u32 = 2;
const MORE_LINES: u32 = 3;

/// The same for a mail that is to be quiet: the name of the sender is read
/// first and can say anything. Spam changes it with every mail.
pub(super) fn is_quiet_text(text: &ApprovedText, facts: &Facts) -> Result<(), Proven> {
    is_text(text, facts)?;
    let mut names = facts.prints.iter().map(|print| &print.sender_name);
    let is_known = names.all(|name| {
        name.as_ref()
            .is_some_and(|name| text.sender_names.contains(name))
    });
    is_known.then_some(()).ok_or(Proven::HasKnownName)
}

/// Whether the mail stays within the bounds of this one text.
pub(super) fn is_text(text: &ApprovedText, facts: &Facts) -> Result<(), Proven> {
    let prints = &facts.prints;
    let mut pairs = Vec::with_capacity(prints.len());
    for print in prints {
        let part = text.parts.iter().find(|part| part.part == print.part);
        pairs.push((part.ok_or(Proven::IsApproved)?, print));
    }
    if pairs.len() != text.parts.len()
        || prints.iter().any(|it| it.subject_mask != text.subject_mask)
    {
        return Err(Proven::IsApproved);
    }
    let every = |holds: fn(&ApprovedPart, &TextPrint) -> bool, proof| {
        let is_proven = pairs.iter().all(|(part, print)| holds(part, print));
        is_proven.then_some(()).ok_or(proof)
    };
    every(
        |part, print| is_within(&print.sentences, &part.known),
        Proven::HasOnlyKnownSentences,
    )?;
    every(has_usual_length, Proven::HasOnlyKnownSentences)?;
    every(
        |part, print| is_within(&part.required, &print.sentences),
        Proven::HasEveryRequiredSentence,
    )?;
    every(has_known_pictures, Proven::HasOnlyKnownParts)?;
    let has_known_files = prints
        .iter()
        .all(|print| is_within(&print.file_types, &text.file_types));
    has_known_files
        .then_some(())
        .ok_or(Proven::HasOnlyKnownParts)
}

fn has_known_pictures(part: &ApprovedPart, print: &TextPrint) -> bool {
    let shown = pictures::shown(print);
    is_within(&print.link_domains, &part.link_domains)
        && is_within(&shown, &part.known_pictures)
        && is_within(&part.required_pictures, &shown)
}

fn is_within<T: Eq + std::hash::Hash>(some: &[T], all: &[T]) -> bool {
    let all: HashSet<_> = all.iter().collect();
    some.iter().all(|one| all.contains(one))
}

fn has_usual_length(part: &ApprovedPart, print: &TextPrint) -> bool {
    let usual: HashMap<_, _> = part.repeated.iter().copied().collect();
    print.repeated.iter().all(|(sentence, count)| {
        let most = usual.get(sentence).copied().unwrap_or(1);
        *count < most.saturating_add(MORE_LINES) || *count <= most.saturating_mul(MORE_TIMES)
    })
}
