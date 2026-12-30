//! Reasons that do not quote the mail.

use crate::model::reason::{Reason, ReasonValue, Rule};

/// A reason that does not stand in the mail.
pub(crate) fn fact(rule: Rule, value: ReasonValue) -> Reason {
    Reason {
        rule,
        value,
        source: None,
    }
}
