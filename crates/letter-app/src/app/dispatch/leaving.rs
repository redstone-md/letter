use chrono::{DateTime, Utc};
use letter_mail::SendPlan;

/// When a letter goes out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leaves {
    /// As soon as nobody can take it back any more.
    At(DateTime<Utc>),
    /// At a time that the user chose.
    Planned(SendPlan),
}

impl Leaves {
    pub fn moment(self) -> DateTime<Utc> {
        match self {
            Self::At(moment) => moment,
            Self::Planned(plan) => plan.at,
        }
    }
}
