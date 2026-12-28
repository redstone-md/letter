//! The user sets or corrects the date of a case.

use chrono::{DateTime, Utc};
use letter_attention::{
    Act, CaseChange, CaseUpdate, Deadline, DeadlineBasis, Ledger, PortError, Quote, ReturnItem,
};
use letter_core::{SourceRange, TextPart};

use super::{Fault, command::Receipt, decisions::Decisions};

impl Decisions {
    /// The date counts from now on, whatever newer rules read.
    pub(super) fn change_date(
        &self,
        receipt: &mut Receipt,
        at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Result<(), Fault> {
        if matches!(receipt.item, ReturnItem::Mail(_)) {
            // A date belongs to a case, so there has to be one.
            self.decide_mails(receipt, Act::NeedsMe, now)?;
            self.repair.place_again(&receipt.before.messages)?;
        }
        let key = self.message(receipt)?;
        let case = self.work.case_of(&key)?;
        let case = case.ok_or_else(|| PortError::NotFound(format!("the case of {key}")))?;
        // The sentence it was read from stays beside the corrected date.
        let quote = case.content.due.map_or_else(no_quote, |due| due.quote);
        let update = CaseUpdate {
            due: Some(Deadline {
                at: Some(at),
                other_reading: None,
                basis: DeadlineBasis::SetByUser,
                is_uncertain: false,
                quote,
            }),
            ..CaseUpdate::default()
        };
        let change = CaseChange::Update {
            case: case.id,
            update: Box::new(update),
        };
        self.work.apply(&key, case.last_news_at, &change)?;
        Ok(())
    }
}

fn no_quote() -> Quote {
    Quote {
        text: String::new(),
        source: SourceRange {
            part: TextPart::Subject,
            start: 0,
            end: 0,
        },
    }
}
