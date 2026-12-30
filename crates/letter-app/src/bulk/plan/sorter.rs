//! Puts each mail into one line of the plan.

use std::collections::{BTreeMap, HashMap, HashSet};

use letter_attention::{Ledger, REASON, Reason, ReasonValue, is_service, registrable_or_self};
use letter_core::{MailKind, Place};
use letter_mail::{FolderRole, MailChange, MailOutline, MailOutlines, MailStore, MessageId};
use letter_work::WorkStore;

use super::{Group, Guard, Plan, PlanLine, Sort};
use crate::bulk::act::BulkAct;

/// What the mail itself does not say.
#[derive(Debug, Default)]
pub struct Known {
    /// Addresses the user has written to, in lower case.
    pub written_to: HashSet<String>,
    /// Domains of organisations that the user called important.
    pub important: HashSet<String>,
    /// Mails whose text the user has decided about.
    pub decided: HashSet<MessageId>,
    /// Mails whose text is not here yet.
    pub unread: HashSet<MessageId>,
}

impl Known {
    fn is_important(&self, email: &str) -> bool {
        let domain = email.rsplit_once('@').map(|(_, domain)| domain);
        domain.is_some_and(|domain| {
            let domain = registrable_or_self(&domain.to_lowercase());
            self.important.contains(&domain)
        })
    }
}

pub struct Sorter<'a> {
    pub act: &'a BulkAct,
    pub outlines: &'a MailOutlines,
}

impl Sorter<'_> {
    /// Reads and sorts everything. It takes a moment for tens of thousands.
    pub fn plan(
        act: BulkAct,
        ids: &[MessageId],
        store: &MailStore,
        work: &WorkStore,
    ) -> anyhow::Result<Plan> {
        let outlines = store.outlines_of(ids)?;
        let sorter = Sorter {
            act: &act,
            outlines: &outlines,
        };
        let known = if act.hides() {
            sorter.look_up(store, work)?
        } else {
            Known::default()
        };
        let (already, lines) = sorter.sort(&known);
        let gone = ids.len().saturating_sub(outlines.messages.len()) as u64;
        Ok(Plan {
            act,
            already,
            gone,
            lines,
        })
    }

    fn look_up(&self, store: &MailStore, work: &WorkStore) -> anyhow::Result<Known> {
        let addresses: Vec<_> = self
            .outlines
            .senders
            .iter()
            .map(|sender| sender.email.as_str())
            .collect();
        let unclear = self.outlines.messages.iter();
        let unclear = unclear.filter(|mail| mail.place == Place::Unclear);
        let unclear: Vec<_> = unclear.map(|mail| mail.id).collect();
        let organisations = work.organisations()?.into_iter();
        let important = organisations
            .filter(|organisation| organisation.is_important)
            .flat_map(|organisation| organisation.domains);
        let mut known = Known {
            written_to: work.written_among(&addresses)?,
            important: important.collect(),
            decided: HashSet::new(),
            unread: store.unread_among(&unclear)?,
        };
        // Reading reasons costs more than the rest, so it is asked last.
        let open: Vec<_> = self
            .outlines
            .messages
            .iter()
            .filter(|mail| self.guard(mail, &known) == Some(Guard::Undecided))
            .map(|mail| mail.id)
            .collect();
        let reasons = store.facts_named(&open, REASON)?;
        let is_decided = |values: &Vec<String>| {
            values
                .iter()
                .filter_map(|value| serde_json::from_str::<Reason>(value).ok())
                .any(|reason| matches!(reason.value, ReasonValue::YouDecided { .. }))
        };
        known.decided = reasons
            .into_iter()
            .filter_map(|(id, values)| is_decided(&values).then_some(id))
            .collect();
        Ok(known)
    }

    /// The lines, and how many mails need nothing.
    pub fn sort(&self, known: &Known) -> (u64, Vec<PlanLine>) {
        let is_open = |mail: &MailOutline| mail.place == Place::NeedsMe;
        let keeps_cases = self.act.settles() && !self.outlines.messages.iter().all(is_open);
        let mut already = 0;
        let mut lines = BTreeMap::<Sort, (PlanLine, HashMap<usize, u64>)>::new();
        for mail in &self.outlines.messages {
            if self.is_as_wanted(mail) {
                already += 1;
                continue;
            }
            let guard = if keeps_cases && is_open(mail) {
                Some(Guard::Case)
            } else {
                self.guard(mail, known)
            };
            let sort = match guard {
                Some(guard) => Sort::Leaves(guard),
                None => Sort::Takes(self.group(mail)),
            };
            let (line, senders) = lines.entry(sort).or_insert_with(|| {
                let line = PlanLine {
                    sort,
                    ids: Vec::new(),
                    is_taken: matches!(sort, Sort::Takes(_)),
                    accounts: BTreeMap::new(),
                    senders: Vec::new(),
                };
                (line, HashMap::new())
            });
            line.ids.push(mail.id);
            *line.accounts.entry(mail.account.clone()).or_default() += 1;
            *senders.entry(mail.sender).or_default() += 1;
        }
        let lines = lines.into_values().map(|(mut line, senders)| {
            line.senders = self.names(senders);
            line
        });
        (already, lines.collect())
    }

    /// One name for each address, however often it signed in another way.
    fn names(&self, counts: HashMap<usize, u64>) -> Vec<(String, u64)> {
        let mut by_address = HashMap::<&str, (&str, u64)>::new();
        for (sender, count) in counts {
            let Some(sender) = self.outlines.senders.get(sender) else {
                continue;
            };
            let known = by_address.entry(&sender.email);
            known.or_insert((sender.display_name(), 0)).1 += count;
        }
        let mut names: Vec<_> = by_address
            .into_values()
            .map(|(name, count)| (name.to_owned(), count))
            .collect();
        names.sort_by(|one, other| (other.1, &one.0).cmp(&(one.1, &other.0)));
        names
    }

    fn is_as_wanted(&self, mail: &MailOutline) -> bool {
        match self.act.change() {
            Some(MailChange::Seen(on)) => mail.seen == *on,
            Some(MailChange::Flagged(on)) => mail.flagged == *on,
            Some(MailChange::Move(role)) => mail.role == *role && *role != FolderRole::Other,
            Some(MailChange::MoveTo(_) | MailChange::Delete) | None => false,
        }
    }

    fn guard(&self, mail: &MailOutline, known: &Known) -> Option<Guard> {
        if !self.act.hides() {
            return None;
        }
        // Wherever it lies: a mail of an open case can stand in the trash or
        // among the spam of the provider, and there it is erased for ever.
        match mail.place {
            Place::NeedsMe => return Some(Guard::Case),
            Place::Unclear if known.unread.contains(&mail.id) => {
                return Some(if is_bulk(mail) {
                    Guard::UnreadBulk
                } else {
                    Guard::Unread
                });
            }
            Place::Unclear => return Some(Guard::Unclear),
            Place::Later => return Some(Guard::Later),
            _ if mail.flagged => return Some(Guard::Starred),
            _ => {}
        }
        let is_out = matches!(mail.role, FolderRole::Trash | FolderRole::Spam);
        if mail.is_outgoing || is_out || mail.place == Place::Spam {
            return None;
        }
        let sender = self.outlines.senders.get(mail.sender);
        let email = sender.map_or("", |sender| sender.email.as_str());
        match mail.place {
            _ if known.written_to.contains(email) => Some(Guard::Known),
            Place::Ordinary
                if !is_bulk(mail)
                    && known.is_important(email)
                    && !known.decided.contains(&mail.id) =>
            {
                Some(Guard::Undecided)
            }
            _ => None,
        }
    }

    fn group(&self, mail: &MailOutline) -> Group {
        if mail.is_outgoing {
            return Group::Own;
        }
        if is_bulk(mail) {
            return Group::Bulk;
        }
        if mail.place == Place::Quiet {
            return Group::Quiet;
        }
        match mail.kind {
            Some(MailKind::Infrastructure) => Group::Notices,
            Some(MailKind::Money | MailKind::Travel) => Group::Money,
            Some(MailKind::Security) => Group::Security,
            Some(MailKind::Person) if !self.is_from_service(mail) => Group::People,
            _ => Group::Rest,
        }
    }

    fn is_from_service(&self, mail: &MailOutline) -> bool {
        let sender = self.outlines.senders.get(mail.sender);
        sender.is_some_and(is_service)
    }
}

fn is_bulk(mail: &MailOutline) -> bool {
    matches!(
        mail.kind,
        Some(MailKind::Newsletter | MailKind::Advert | MailKind::Social)
    )
}
