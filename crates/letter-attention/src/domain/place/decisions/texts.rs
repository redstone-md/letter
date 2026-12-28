//! Decisions about a wording, and which mail they reach.

use chrono::{DateTime, Utc};
use letter_core::PortError;

use super::{Decisions, keep_newest};
use crate::{
    domain::{gate, names, place::newsletter, relation::came_as_ever, texts::resembles},
    model::{
        approval::Approval,
        decision::{Act, Decision, Target},
        evidence::Evidence,
        facts::Facts,
        sender::Standing,
        text::{TextKey, TextPrint},
    },
    ports::{history::History, ledger::Ledger},
};

/// One message beside the decided texts of its sender.
struct Reader<'a> {
    evidence: &'a Evidence,
    facts: &'a Facts,
    history: &'a dyn History,
}

impl Decisions {
    pub(super) fn read_texts(
        &mut self,
        evidence: &Evidence,
        facts: &Facts,
        history: &dyn History,
        ledger: &dyn Ledger,
        approvals: &[Approval],
    ) -> Result<(), PortError> {
        let reader = Reader {
            evidence,
            facts,
            history,
        };
        self.text = self.approved.decision.take();
        for approval in approvals
            .iter()
            .filter(|it| gate::is_other_version(it, facts))
        {
            let keys = &approval.text.keys;
            self.changed |=
                approval.act != Act::StayVisible || !reader.is_usual(&reader.decided(keys)?)?;
        }
        for decision in ledger.text_decisions(&facts.sender.party)? {
            let Target::Text(keys) = &decision.content.target else {
                continue;
            };
            let act = decision.content.act;
            // Quiet needs the bounds of the text, and they stand in its approval.
            let is_approval = approvals.iter().any(|it| it.decision == decision.id);
            if is_approval || act == Act::Quiet {
                continue;
            }
            let is_same = is_same_text(facts, keys);
            match act {
                Act::AlwaysForward | Act::Pin => {
                    if is_same || reader.is_alike(&reader.decided(keys)?) {
                        keep_newest(&mut self.forward, decision);
                    }
                }
                Act::StayVisible | Act::Spam | Act::NotACase => {
                    if is_same && reader.believes(act)? {
                        keep_newest(&mut self.text, decision);
                    } else if act != Act::NotACase
                        && (is_same || reader.is_other_version(act, keys)?)
                    {
                        self.changed = true;
                    }
                }
                _ => {}
            }
        }
        // The later of two decisions about one text counts.
        let later = |one: &Option<Decision>, other: &Option<Decision>| match (one, other) {
            (Some(one), Some(other)) => one.at > other.at,
            _ => false,
        };
        if later(&self.text, &self.forward) {
            self.forward = None;
        }
        Ok(())
    }
}

impl Reader<'_> {
    /// Servers of the user rarely sign their mail. "Stay visible" only leaves a
    /// mail in the list of all mail, so there the usual way is proof enough.
    fn believes(&self, act: Act) -> Result<bool, PortError> {
        Ok(self.facts.sender.standing == Standing::Proven
            || (act == Act::StayVisible
                && came_as_ever(self.evidence, &self.facts.sender, self.history)?))
    }

    /// Whether the user has to look at it because it differs from what he
    /// decided about.
    fn is_other_version(&self, act: Act, keys: &[TextKey]) -> Result<bool, PortError> {
        let decided = self.decided(keys)?;
        Ok(self.is_alike(&decided) && !(act == Act::StayVisible && self.is_usual(&decided)?))
    }

    /// Every issue of a newsletter has a text of its own. To let one pass must
    /// not hold back the next, which would pass without any decision. The same
    /// goes for a notice with another name.
    fn is_usual(&self, decided: &[TextPrint]) -> Result<bool, PortError> {
        Ok(newsletter::goes_to_many(self.evidence, self.facts)
            || names::differ_only(self.evidence, self.facts, decided, self.history)?)
    }

    /// The decided texts are looked up as such, not as history: a decision also
    /// counts for mail that arrived before it.
    fn decided(&self, keys: &[TextKey]) -> Result<Vec<TextPrint>, PortError> {
        let mut decided = Vec::new();
        for key in keys {
            let text = self.history.text(key, DateTime::<Utc>::MAX_UTC)?;
            decided.extend(text.map(|text| text.print));
        }
        Ok(decided)
    }

    fn is_alike(&self, decided: &[TextPrint]) -> bool {
        let mut prints = self.facts.prints.iter();
        prints.any(|print| decided.iter().any(|decided| resembles(print, decided)))
    }
}

/// Every displayed alternative is one of the decided ones, and none of those is
/// missing.
fn is_same_text(facts: &Facts, keys: &[TextKey]) -> bool {
    !facts.prints.is_empty()
        && facts.prints.iter().all(|print| print.is_complete)
        && facts.prints.iter().all(|print| keys.contains(&print.key))
        && keys
            .iter()
            .all(|key| facts.prints.iter().any(|print| print.key == *key))
}
