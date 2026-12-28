//! What becomes of the case that a letter answers. It is written down with the
//! letter and carried out when that is out.

use gpui::Context;
use letter_attention::{CaseDraft, CaseId, ReturnItem};

use crate::{
    app::triage::{Command, Wait},
    session::{Session, attention::PATIENCE},
    shared::calendar::in_working_days,
};

/// What happens to an open case when its answer is out (section 5.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterSending {
    Close,
    /// Away until they answer, for some working days at most.
    Wait,
    /// It stays on Now.
    Keep,
}

impl AfterSending {
    /// What is offered for a case, the usual one first. One with a date or a
    /// loss is never put away by an answer alone.
    pub fn choices(case: &CaseDraft) -> [Self; 2] {
        if case.is_settled_by_mail() {
            [Self::Close, Self::Wait]
        } else {
            [Self::Keep, Self::Close]
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Close => "close",
            Self::Wait => "wait",
            Self::Keep => "keep",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaseEnd {
    pub case: CaseId,
    pub after: AfterSending,
}

impl CaseEnd {
    /// As it stands in the outbox.
    pub fn written(self) -> String {
        format!("{}:{}", self.after.name(), self.case.0)
    }

    /// `None` for a wish of another program version. The case stays in sight.
    pub fn read(written: &str) -> Option<Self> {
        let (name, case) = written.split_once(':')?;
        let known = [AfterSending::Close, AfterSending::Wait, AfterSending::Keep];
        Some(Self {
            case: CaseId(case.parse().ok()?),
            after: known.into_iter().find(|after| after.name() == name)?,
        })
    }
}

impl Session {
    /// Settles the case that was answered, as the line above the answer said.
    pub(in crate::session) fn end_case(&mut self, end: CaseEnd, cx: &mut Context<Self>) {
        let case = ReturnItem::Case(end.case);
        // Somebody settled it before the letter was out.
        if self.open_case(&case).is_none() {
            return;
        }
        match end.after {
            AfterSending::Keep => {}
            AfterSending::Close => self.decide(case, Command::Done, cx),
            AfterSending::Wait => {
                let wait = Wait {
                    until: in_working_days(PATIENCE),
                    until_answer: true,
                    note: String::new(),
                };
                self.decide(case, Command::Later(wait), cx);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wish_for_a_case_survives_the_outbox() {
        let end = CaseEnd {
            case: CaseId(12),
            after: AfterSending::Wait,
        };
        assert_eq!(CaseEnd::read(&end.written()), Some(end));
        assert_eq!(CaseEnd::read("remind:12"), None);
        assert_eq!(CaseEnd::read("close"), None);
    }
}
