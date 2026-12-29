//! What Letter did with the mail that arrived: quiet for which reason, spam,
//! and what it brought back from the spam folders.

use std::collections::{BTreeMap, HashMap, HashSet};

use letter_attention::{History, REASON, Reason, ReasonValue};
use letter_core::{MailKind, Place};
use letter_mail::{FolderRole, MailOutline, MailOutlines, MessageId};
use rust_i18n::t;

use super::{Extent, JournalReader};
use crate::{
    attention::reason_words,
    journal::{
        entry::{By, Entry, Fate, Inside, Name, Sum},
        words::names,
    },
    shared::{phrase::colon, plural::plural},
};

impl JournalReader {
    pub(super) fn arrivals(&self, extent: &Extent) -> anyhow::Result<(Sum, Vec<Entry>)> {
        let arrived = self.store.arrivals_since(extent.since())?;
        let ids: Vec<_> = arrived.iter().rev().map(|arrival| arrival.id).collect();
        let mut outlines = self.store.outlines_of(&ids)?;
        if let Some(account) = &extent.account {
            outlines.messages.retain(|mail| mail.account == *account);
        }
        let mut places = BTreeMap::<u8, u64>::new();
        for mail in &outlines.messages {
            *places.entry(rank(mail.place)).or_default() += 1;
        }
        let sum = Sum {
            received: outlines.messages.len() as u64,
            places: Place::ALL
                .into_iter()
                .filter_map(|place| Some((place, *places.get(&rank(place))?)))
                .collect(),
        };
        let mut entries = self.quiet(&outlines)?;
        entries.extend(self.new_senders(&outlines, extent)?);
        entries.extend(self.spam(&outlines));
        Ok((sum, entries))
    }

    /// One entry for each cause.
    fn quiet(&self, outlines: &MailOutlines) -> anyhow::Result<Vec<Entry>> {
        let quiet = || {
            outlines
                .messages
                .iter()
                .filter(|it| it.place == Place::Quiet)
        };
        let single: Vec<_> = quiet().filter(|it| !is_bulk(it)).map(|it| it.id).collect();
        let reasons = self.store.facts_named(&single, REASON)?;
        let mut causes = HashMap::<String, Vec<&MailOutline>>::new();
        for mail in quiet() {
            let cause = if is_bulk(mail) {
                t!("journal.bulk").into_owned()
            } else {
                let reasons = reasons.get(&mail.id);
                reasons.map_or_else(|| t!("journal.no_reason").into_owned(), |it| cause(it))
            };
            causes.entry(cause).or_default().push(mail);
        }
        let entries = causes.into_iter().map(|(cause, mails)| {
            let senders = senders(&mails, outlines);
            let detail = colon(&cause, senders);
            self.placed(Name::Quiet(cause), "journal.made_quiet", detail, &mails)
        });
        Ok(entries.collect())
    }

    /// A new sender of bulk mail was quiet from the first mail on, so the user
    /// can see here that it exists.
    fn new_senders(
        &self,
        outlines: &MailOutlines,
        extent: &Extent,
    ) -> anyhow::Result<Option<Entry>> {
        let since = extent.since();
        let quiet = outlines.messages.iter();
        let quiet = quiet.filter(|mail| mail.place == Place::Quiet && is_bulk(mail));
        let mut known = HashMap::<&str, bool>::new();
        let mut mails = Vec::new();
        for mail in quiet {
            let Some(sender) = outlines.senders.get(mail.sender) else {
                continue;
            };
            let email = sender.email.as_str();
            if !known.contains_key(email) {
                let history = self.work.address(&email.to_lowercase(), self.now)?;
                let is_new = history.first_seen.is_some_and(|first| first >= since);
                known.insert(email, is_new);
            }
            if known[email] {
                mails.push(mail);
            }
        }
        if mails.is_empty() {
            return Ok(None);
        }
        let new = known.values().filter(|is_new| **is_new).count() as u64;
        let mut entry = self.placed(
            Name::NewSenders,
            "journal.new_senders",
            senders(&mails, outlines),
            &mails,
        );
        entry.count = plural("journal.senders", new);
        // They stand among the quiet ones as well.
        entry.mails = 0;
        Ok(Some(entry))
    }

    fn spam(&self, outlines: &MailOutlines) -> Vec<Entry> {
        let entry = |name, title, mails: Vec<&MailOutline>| {
            let detail = senders(&mails, outlines);
            (!mails.is_empty()).then(|| self.placed(name, title, detail, &mails))
        };
        let all = || outlines.messages.iter();
        let spam = all().filter(|mail| mail.place == Place::Spam).collect();
        let found = all().filter(|mail| {
            mail.role == FolderRole::Spam && matches!(mail.place, Place::NeedsMe | Place::Unclear)
        });
        let found = found.collect();
        [
            entry(Name::Spam, "journal.spam", spam),
            entry(Name::FoundInSpam, "journal.found_in_spam", found),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn placed(&self, name: Name, title: &str, detail: String, mails: &[&MailOutline]) -> Entry {
        let ids: Vec<MessageId> = mails.iter().map(|mail| mail.id).collect();
        let accounts: HashSet<_> = mails.iter().map(|mail| &mail.account).collect();
        let mut accounts: Vec<_> = accounts.into_iter().cloned().collect();
        accounts.sort_unstable();
        let newest = ids.iter().max().and_then(|id| id.listed_at());
        Entry {
            name,
            by: By::Letter,
            at: newest.unwrap_or(self.now),
            is_day: false,
            title: t!(title).into_owned(),
            count: plural("list.of_mail", ids.len() as u64),
            detail,
            accounts,
            mails: ids.len() as u64,
            inside: Inside::Mails(ids.into()),
            fate: Fate::Settled,
            has_trouble: false,
        }
    }
}

fn rank(place: Place) -> u8 {
    let position = Place::ALL.into_iter().position(|other| other == place);
    position
        .and_then(|it| u8::try_from(it).ok())
        .unwrap_or(u8::MAX)
}

fn is_bulk(mail: &MailOutline) -> bool {
    matches!(
        mail.kind,
        Some(MailKind::Newsletter | MailKind::Advert | MailKind::Social)
    )
}

/// The strongest reason, without the count that differs from mail to mail.
fn cause(reasons: &[String]) -> String {
    let reason = reasons
        .iter()
        .find_map(|reason| serde_json::from_str::<Reason>(reason).ok());
    match reason {
        Some(mut reason) => {
            if let ReasonValue::YouDecided { alike, .. } = &mut reason.value {
                *alike = 0;
            }
            reason_words(&reason)
        }
        None => t!("journal.no_reason").into_owned(),
    }
}

/// `Shelf Life, Tool Shed and 4 more`, the busiest first.
fn senders(mails: &[&MailOutline], outlines: &MailOutlines) -> String {
    let mut counts = HashMap::<&str, u64>::new();
    for mail in mails {
        if let Some(sender) = outlines.senders.get(mail.sender) {
            *counts.entry(sender.display_name()).or_default() += 1;
        }
    }
    let mut counts: Vec<_> = counts.into_iter().collect();
    counts.sort_by_key(|(name, count)| (std::cmp::Reverse(*count), *name));
    names(counts.into_iter().map(|(name, _)| name))
}
