use letter_attention::{Act, Case, DecidedBy, Ledger, MessageKey, ReasonValue, ReturnItem, Target};

use super::{
    super::attention_state::{CameBack, CameBackWhy},
    board::BoardReader,
};
use crate::app::triage::Fault;

impl BoardReader {
    /// Whether a case stands open because "Later" ended. Newer mail in it is a
    /// better reason.
    pub(super) fn came_back(&self, case: &Case) -> Result<Option<CameBack>, Fault> {
        let is_answered = || {
            let mut reasons = case.content.reasons.iter();
            reasons.any(|reason| reason.value == ReasonValue::AwaitedAnswer)
        };
        let mut found = self.end_of_wait(&ReturnItem::Case(case.id), is_answered)?;
        for key in &case.messages {
            if found.is_none() && self.was_brought_back(key)? {
                found = self.end_of_wait(&ReturnItem::Mail(key.clone()), || true)?;
            }
        }
        Ok(found.filter(|back| back.at >= case.last_news_at))
    }

    /// A wait that the user ended, also by undo, says nothing.
    fn end_of_wait(
        &self,
        item: &ReturnItem,
        is_answered: impl FnOnce() -> bool,
    ) -> Result<Option<CameBack>, Fault> {
        let Some((away, at)) = self.work.last_return(item)? else {
            return Ok(None);
        };
        let content = away.content;
        let why = match (at >= content.due, content.until_answer) {
            (true, true) => CameBackWhy::NoAnswer,
            (true, false) => CameBackWhy::Date,
            (false, true) if is_answered() => CameBackWhy::Answer,
            (false, _) => return Ok(None),
        };
        Ok(Some(CameBack {
            at,
            put_away_at: away.put_away_at,
            why,
            note: content.note,
        }))
    }

    /// Letter itself decided for the mail when its time had come.
    fn was_brought_back(&self, key: &MessageKey) -> Result<bool, Fault> {
        let decision = self.work.decision(&Target::Mail(key.clone()))?;
        Ok(decision.is_some_and(|decision| {
            let content = decision.content;
            content.by == DecidedBy::Letter && content.act == Act::NeedsMe
        }))
    }
}
