//! Conditions that narrow a list where it stands.

use chrono::{DateTime, Utc};
use letter_core::MailKind;
use letter_mail::ListFilter;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListChip {
    Unread,
    Files,
    People,
    Notices,
    Newsletters,
    Money,
}

impl ListChip {
    pub const ALL: [Self; 6] = [
        Self::Unread,
        Self::Files,
        Self::People,
        Self::Notices,
        Self::Newsletters,
        Self::Money,
    ];

    fn kinds(self) -> &'static [MailKind] {
        match self {
            Self::Unread | Self::Files => &[],
            Self::People => &[MailKind::Person],
            Self::Notices => &[
                MailKind::Infrastructure,
                MailKind::Security,
                MailKind::Social,
                MailKind::Travel,
            ],
            Self::Newsletters => &[MailKind::Newsletter, MailKind::Advert],
            Self::Money => &[MailKind::Money],
        }
    }
}

/// The chips that are pressed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListChips(Vec<ListChip>);

impl ListChips {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn has(&self, chip: ListChip) -> bool {
        self.0.contains(&chip)
    }

    pub fn toggle(&mut self, chip: ListChip) {
        if self.has(chip) {
            self.0.retain(|other| *other != chip);
        } else {
            self.0.push(chip);
        }
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Two types mean either of them; everything else has to hold together.
    /// Unread mail from before `start` does not count.
    pub fn filter(&self, start: Option<DateTime<Utc>>) -> ListFilter {
        ListFilter {
            unread_since: self
                .has(ListChip::Unread)
                .then(|| start.unwrap_or(DateTime::<Utc>::MIN_UTC)),
            with_files: self.has(ListChip::Files),
            kinds: self
                .0
                .iter()
                .flat_map(|chip| chip.kinds())
                .copied()
                .collect(),
            ..ListFilter::default()
        }
    }
}
