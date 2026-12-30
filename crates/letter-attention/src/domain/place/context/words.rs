//! Reasons that do not quote the mail.

use crate::model::{
    finding::{Finding, What},
    reason::{Reason, ReasonValue, Rule},
};

/// A reason that does not stand in the mail.
pub(crate) fn fact(rule: Rule, value: ReasonValue) -> Reason {
    Reason {
        rule,
        value,
        source: None,
    }
}

/// What the mail asks of the user. "Bring your passport" is no question.
pub(crate) fn asking(rule: Rule, finding: &Finding) -> Reason {
    let value = if finding.what == What::Question {
        ReasonValue::AsksQuestion
    } else {
        ReasonValue::AsksFor
    };
    Reason {
        source: Some(finding.source),
        ..fact(rule, value)
    }
}
