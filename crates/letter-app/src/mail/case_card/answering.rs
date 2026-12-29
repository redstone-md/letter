//! Where the other side of a case takes an answer.

use letter_attention::{AnswerWay, Party, What};

use super::{super::dossier::CaseFile, facts::found};

impl CaseFile {
    /// A person is answered by mail. Only of a company, or where the mail
    /// itself says so, is the way worth a line.
    pub(super) fn has_answer_way(&self) -> bool {
        self.answers_elsewhere() || self.answer_way() != AnswerWay::Unknown
    }

    /// Whether the other side may keep a panel for answers: not somebody to
    /// whom the user writes letters.
    pub(super) fn answers_elsewhere(&self) -> bool {
        matches!(self.case.content.party, Party::Organisation(_))
            && !self.letters.iter().any(|(_, letter)| letter.is_personal())
    }

    /// The mail names the panel and an answer by mail, and the user has not
    /// said which one counts.
    pub(super) fn takes_mail_too(&self) -> bool {
        let set = self.organisation.as_ref().map(|known| known.answer_way);
        let names = |way| found(self, |what| *what == What::AnswerWay(way)).is_some();
        set.is_none_or(|way| way == AnswerWay::Unknown)
            && names(AnswerWay::Panel)
            && names(AnswerWay::Mail)
    }
}
