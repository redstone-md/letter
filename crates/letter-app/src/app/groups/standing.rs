//! What the user decided about a group, as its newest mails show it.

use chrono::{DateTime, Utc};
use letter_attention::{Act, Ledger as _, Place, ReasonValue, Target, read_records};
use letter_mail::{MailError, MessageId};

use super::GroupReader;
use crate::app::triage::{Agreement, Consent, Fault, kept_target};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Standing {
    #[default]
    Undecided,
    StaysVisible {
        since: DateTime<Utc>,
    },
    Quiet(Agreement),
    /// Nothing is quiet yet; the user looks at what would be.
    Trial(Agreement),
    /// Agreed a moment ago; its newest mails are judged again right now.
    Applying(Agreement),
    /// Only one of the two texts of a pair is quiet, or the newest mail was not.
    Partly(Agreement),
}

impl Standing {
    pub fn agreement(&self) -> Option<&Agreement> {
        match self {
            Self::Quiet(agreement)
            | Self::Trial(agreement)
            | Self::Applying(agreement)
            | Self::Partly(agreement) => Some(agreement),
            Self::Undecided | Self::StaysVisible { .. } => None,
        }
    }

    fn with(self, other: Self) -> Self {
        match (self, other) {
            (one, other) if one == other => one,
            // One of its texts was judged already.
            (Self::Quiet(_), applying @ Self::Applying(_))
            | (applying @ Self::Applying(_), Self::Quiet(_)) => applying,
            // What nobody decided about is in sight as well.
            (kept @ Self::StaysVisible { .. }, Self::Undecided | Self::StaysVisible { .. })
            | (Self::Undecided, kept @ Self::StaysVisible { .. }) => kept,
            (one, other) => match one.agreement().or(other.agreement()) {
                Some(agreement) => Self::Partly(agreement.clone()),
                None => Self::Undecided,
            },
        }
    }
}

impl GroupReader {
    /// Taken from the mails themselves, so that a group is never called quiet
    /// while its newest mail stands in sight.
    pub(super) fn standing(&self, newest: &[MessageId]) -> Result<Standing, Fault> {
        let mut standing: Option<Standing> = None;
        for id in newest {
            let one = match self.standing_of(*id) {
                // It was dropped a moment ago.
                Err(Fault::Mail(MailError::MessageNotFound(_))) => continue,
                other => other?,
            };
            standing = Some(match standing {
                Some(before) => before.with(one),
                None => one,
            });
        }
        Ok(standing.unwrap_or_default())
    }

    fn standing_of(&self, id: MessageId) -> Result<Standing, Fault> {
        let decisions = &self.desk.decisions;
        let judged = decisions.agreement_of(id)?;
        let is_judged = judged.is_some();
        let agreement = match judged {
            None => decisions.agreement_for(id)?,
            known => known,
        };
        if let Some(agreement) = agreement {
            if agreement.trial_until.is_some() {
                return Ok(Standing::Trial(agreement));
            }
            if is_judged && self.store.place_of(id)? == Place::Quiet {
                return Ok(Standing::Quiet(agreement));
            }
            if self.desk.is_judged_soon(id)? {
                return Ok(Standing::Applying(agreement));
            }
            let is_general = agreement.consent == Consent::Newsletter(Target::every_newsletter());
            if is_judged || !is_general {
                return Ok(Standing::Partly(agreement));
            }
        }
        let reasons = read_records(&self.store.facts(id)?).reasons;
        let since = reasons.iter().find_map(|reason| match reason.value {
            ReasonValue::YouDecided {
                act: Act::StayVisible,
                at,
                ..
            } => Some(at),
            _ => None,
        });
        Ok(
            since.map_or(Standing::Undecided, |since| Standing::StaysVisible {
                since,
            }),
        )
    }

    pub(super) fn kept_visible(&self, target: &Target) -> Result<Standing, Fault> {
        let decision = self.work.decision(&kept_target(target))?;
        let decision = decision.filter(|it| it.content.act == Act::StayVisible);
        Ok(
            decision.map_or(Standing::Undecided, |decision| Standing::StaysVisible {
                since: decision.at,
            }),
        )
    }

    pub(super) fn every_newsletter(&self) -> Result<Standing, Fault> {
        let every = Target::every_newsletter();
        let agreement = self.desk.decisions.agreement_about(every)?;
        Ok(agreement.map_or(Standing::Undecided, Standing::Quiet))
    }
}
