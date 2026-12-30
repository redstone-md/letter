//! The numbers and addresses of a mail beside those of earlier mail.

use chrono::{DateTime, Utc};
use letter_core::{PortError, SourceRange};

use super::Context;
use crate::{
    domain::{
        addresses::{addresses, new_one},
        figures::{first_beyond, odd_one},
        habit::Habit,
    },
    model::{
        evidence::Evidence,
        facts::{Facts, MailKind},
        figure::Figure,
        parties::Party,
        reason::Rule,
        sender::{Relation, Standing},
    },
    ports::history::History,
};

/// Mails whose numbers show what is usual.
const COMPARED_MAILS: usize = 60;

/// Offers have another price each time and speak of other people, so only
/// notices and people are asked. `is_settled` tells that the user keeps such
/// mail in the list of all mail.
pub(super) fn unusual(
    evidence: &Evidence,
    facts: &Facts,
    history: &dyn History,
    habit: &Habit,
    is_settled: bool,
) -> Result<Option<(Rule, SourceRange)>, PortError> {
    let is_offer = matches!(facts.kind, MailKind::Advert | MailKind::Social);
    if is_offer || facts.sender.standing != Standing::Proven {
        return Ok(None);
    }
    let at = evidence.seen_from();
    let mut odd = odd_figure(facts, history, at)?;
    if odd.is_none() && is_settled && facts.text.language.is_none() {
        odd = figure_beyond(evidence, facts, history, at)?;
    }
    if let Some(source) = odd {
        return Ok(Some((Rule::OddFigure, source)));
    }
    let source = new_address(evidence, facts, habit);
    Ok(source.map(|source| (Rule::NewAddress, source)))
}

/// People name each other all the time. A service that Letter knows hardly
/// ever does, unless it is made for it.
fn new_address(evidence: &Evidence, facts: &Facts, habit: &Habit) -> Option<SourceRange> {
    let is_person = matches!(facts.sender.party, Party::Person(_))
        || matches!(facts.sender.relation, Relation::KnownPerson { .. });
    if is_person || !facts.sender.relation.is_known() {
        return None;
    }
    let part = evidence.content.alternatives.first()?;
    let is_mine = |email: &str| evidence.receiver.is_mine(email);
    let found = addresses(part, &facts.sender.address, is_mine);
    if found.is_empty() {
        return None;
    }
    let earlier = habit.texts.iter().flat_map(|text| &text.print.addresses);
    new_one(&found, earlier.copied().collect())
}

fn odd_figure(
    facts: &Facts,
    history: &dyn History,
    at: DateTime<Utc>,
) -> Result<Option<SourceRange>, PortError> {
    if facts.figures.is_empty() {
        return Ok(None);
    }
    let earlier = earlier_figures(facts, history, at)?;
    Ok(odd_one(&facts.figures, &earlier, at).map(|found| found.source))
}

/// Nobody can say of the numbers in another language that a fever is one. So a
/// decision about its mail reaches no further than the numbers of the others.
fn figure_beyond(
    evidence: &Evidence,
    facts: &Facts,
    history: &dyn History,
    at: DateTime<Utc>,
) -> Result<Option<SourceRange>, PortError> {
    let Some(part) = evidence.content.alternatives.first() else {
        return Ok(None);
    };
    let earlier = earlier_figures(facts, history, at)?;
    Ok(first_beyond(&facts.figures, &earlier, &part.text).map(|found| found.source))
}

impl Context<'_> {
    pub fn earlier_figures(&self, history: &dyn History) -> Result<Vec<Vec<Figure>>, PortError> {
        earlier_figures(self.facts, history, self.at)
    }
}

/// The newest mail first.
fn earlier_figures(
    facts: &Facts,
    history: &dyn History,
    at: DateTime<Utc>,
) -> Result<Vec<Vec<Figure>>, PortError> {
    history.figures_of(&facts.sender.party, at, COMPARED_MAILS)
}
