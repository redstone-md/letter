//! The numbers of a mail beside those of earlier mail.

use chrono::{DateTime, Utc};
use letter_core::{PortError, SourceRange};

use crate::{
    domain::figures::odd_one,
    model::{
        facts::{Facts, MailKind},
        sender::Standing,
    },
    ports::history::History,
};

/// Mails whose numbers show what is usual.
const COMPARED_MAILS: usize = 60;

/// Offers have another price each time, so only notices and people are asked.
pub(super) fn odd_figure(
    facts: &Facts,
    history: &dyn History,
    at: DateTime<Utc>,
) -> Result<Option<SourceRange>, PortError> {
    let is_offer = matches!(facts.kind, MailKind::Advert | MailKind::Social);
    if facts.figures.is_empty() || is_offer || facts.sender.standing != Standing::Proven {
        return Ok(None);
    }
    let earlier = history.figures_of(&facts.sender.party, at, COMPARED_MAILS)?;
    Ok(odd_one(&facts.figures, &earlier).map(|found| found.source))
}
