//! Which mails of Unclear share a line.

use letter_attention::{Facts, MailKind, Party, Relation, SenderFacts, TextKey, UnclearGroup};
use letter_mail::MessageSummary;

use crate::session::{
    attention_state::{UnclearEntry, UnclearRow},
    now_list::first_words,
};

/// How a mail stands among the others of these days.
pub(super) struct Seen {
    /// Its sender has written several that begin alike.
    pub is_repeated: bool,
    pub is_due: bool,
}

impl Seen {
    /// The rules see one mail, the screen sees all of them: what may matter
    /// today leaves its group, and what a machine repeats gets one line.
    pub fn line_of(
        &self,
        row: &UnclearRow,
        group: Option<UnclearGroup>,
        facts: Option<&Facts>,
    ) -> Option<UnclearGroup> {
        if row.is_unusual() {
            // Below "12 different texts" nobody would see the odd number.
            return None;
        }
        if matches!(group, None | Some(UnclearGroup::Text(_))) {
            if facts.is_some_and(is_from_known_person) {
                return group;
            }
            if row.is_noticed() {
                // Nor the one text among them that looked important.
                return row.text.clone().map(UnclearGroup::Text).or(group);
            }
        }
        match (&group, facts) {
            // Each of these may be the one mail that matters today.
            (Some(UnclearGroup::UnconfirmedUrgent), _) if self.is_due && !self.is_repeated => None,
            // A guard that writes for every ban has a text for every machine.
            (Some(UnclearGroup::Text(_)), Some(facts)) if self.is_repeated => {
                Some(UnclearGroup::FirstSeen(facts.sender.party.clone()))
            }
            // The first one of them stands among all that is new otherwise.
            (None | Some(UnclearGroup::NewPeople | UnclearGroup::NewServices), Some(facts))
                if self.is_repeated && row.is_routine() && facts.answers.is_none() =>
            {
                shared_line(row, facts).or(group)
            }
            _ => group,
        }
    }
}

/// A machine that has no marks of one looks like a person, but no person sends
/// the same words three times. Somebody the user knows is never folded.
fn shared_line(row: &UnclearRow, facts: &Facts) -> Option<UnclearGroup> {
    let Facts { sender, .. } = facts;
    let is_person = facts.kind == MailKind::Person || matches!(sender.party, Party::Person(_));
    if facts.is_bulk || !is_person {
        Some(UnclearGroup::FirstSeen(sender.party.clone()))
    } else if is_known_person(sender) {
        None
    } else {
        row.text.clone().map(UnclearGroup::Text)
    }
}

fn is_from_known_person(facts: &Facts) -> bool {
    !facts.is_bulk && is_known_person(&facts.sender)
}

fn is_known_person(sender: &SenderFacts) -> bool {
    matches!(sender.relation, Relation::KnownPerson { .. })
}

/// Mail of one sender whose subjects begin alike.
pub(super) fn kind(message: &MessageSummary) -> (String, Vec<String>) {
    (message.from.email.clone(), first_words(&message.subject))
}

/// The lines of these entries, each text on one line of its own.
pub(super) fn lines(entries: Vec<UnclearEntry>) -> Vec<UnclearEntry> {
    let mut lines: Vec<UnclearEntry> = Vec::new();
    for line in entries.into_iter().flat_map(by_text) {
        // The first mail of a machine is judged unlike the later ones, so one
        // text may come from two groups.
        let is_text = matches!(line.group, Some(UnclearGroup::Text(_)));
        let same = lines
            .iter_mut()
            .find(|it| is_text && it.group == line.group);
        match same {
            Some(same) => {
                same.rows.extend(line.rows);
                same.rows.sort_by_key(|row| std::cmp::Reverse(row.id));
            }
            None => lines.push(line),
        }
    }
    // A group of one is that row.
    for line in lines.iter_mut().filter(|line| line.rows.len() == 1) {
        line.group = None;
    }
    lines
}

/// A text that came once must not go with one that came a hundred times: the
/// hundred are settled with one press. So each repeated text gets a line of its
/// own, and those that came once share theirs.
fn by_text(mut entry: UnclearEntry) -> Vec<UnclearEntry> {
    let is_of_new = matches!(
        entry.group,
        Some(UnclearGroup::FirstSeen(_) | UnclearGroup::NewServices)
    );
    let mut lines = Vec::new();
    if is_of_new {
        let mut texts: Vec<(TextKey, Vec<UnclearRow>)> = Vec::new();
        let mut unknown = Vec::new();
        for row in entry.rows {
            let Some(text) = row.text.clone() else {
                unknown.push(row);
                continue;
            };
            match texts.iter_mut().find(|(known, _)| *known == text) {
                Some((_, rows)) => rows.push(row),
                None => texts.push((text, vec![row])),
            }
        }
        let (once, repeated): (Vec<_>, Vec<_>) =
            texts.into_iter().partition(|(_, rows)| rows.len() == 1);
        entry.rows = once.into_iter().flat_map(|(_, rows)| rows).collect();
        entry.rows.extend(unknown);
        entry.rows.sort_by_key(|row| std::cmp::Reverse(row.id));
        lines.extend(repeated.into_iter().map(|(text, rows)| UnclearEntry {
            group: Some(UnclearGroup::Text(text)),
            rows,
        }));
    }
    if !entry.rows.is_empty() {
        lines.insert(0, entry);
    }
    lines
}
