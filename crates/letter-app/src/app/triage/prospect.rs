//! How far a command would reach, asked before it is given (section 7.7).

use letter_attention::{ReturnItem, Target};

use super::{Fault, decisions::Decisions, reach::Reach};

/// A target with the number of mails it reaches so far.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extent {
    pub target: Target,
    pub alike: usize,
}

/// What the commands about an item would decide about. `None` where only the
/// mail itself can be decided about.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Prospect {
    /// "Always bring forward" and "not a case".
    pub text: Option<Extent>,
    /// "Stay visible".
    pub visible: Option<Extent>,
    pub spam: Option<Extent>,
}

impl Decisions {
    pub fn prospect(&self, item: &ReturnItem) -> Result<Prospect, Fault> {
        let keys = match item {
            ReturnItem::Case(_) => self.case_of(item)?.map(|case| case.messages),
            ReturnItem::Mail(key) => Some(vec![key.clone()]),
        };
        for key in keys.unwrap_or_default().iter().rev() {
            let Some(id) = self.store.ids_of(key)?.first().copied() else {
                continue;
            };
            let Some(reach) = Reach::of(&self.store, id)? else {
                break;
            };
            return Ok(Prospect {
                text: self.extent(reach.text())?,
                visible: self.extent(reach.visible())?,
                spam: self.extent(reach.spam(&self.work)?)?,
            });
        }
        Ok(Prospect::default())
    }

    fn extent(&self, target: Option<Target>) -> Result<Option<Extent>, Fault> {
        let Some(target) = target else {
            return Ok(None);
        };
        let alike = self.count(&target)?;
        Ok(Some(Extent { target, alike }))
    }

    pub(super) fn count(&self, target: &Target) -> Result<usize, Fault> {
        Ok(self.reached(target)?.map_or(0, |keys| keys.len()))
    }
}
