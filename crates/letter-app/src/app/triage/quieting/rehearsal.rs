//! Shows on the mail of the last 90 days what an agreement would have done.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use chrono::{DateTime, Utc};
use letter_attention::{
    ApprovedText, Example, Facts, Hindrance, History, MessageKey, Party, QuietPreview, Relation,
    SenderCheck, ServiceState, SmallReader, Target, Triage, WordRules,
};
use letter_mail::{MailStore, MessageId};
use letter_work::WorkStore;

use super::{
    Consent,
    examples::{Examples, MOST, Read, WINDOW, is_marked, newsletter_of, target_of},
    preview::{Rehearsal, RehearsedMail, RehearsedText, Role, Tried, Why},
    trying::mail,
};
use crate::app::triage::{EvidenceMaker, Fault, affected::Affected};

/// It blocks; run it away from the interface.
pub struct Rehearser {
    pub(super) examples: Examples,
    words: Arc<WordRules>,
    senders: Arc<SenderCheck>,
    reader: Arc<SmallReader>,
    pub(super) affected: Arc<Affected>,
}

impl Rehearser {
    pub fn new(
        store: Arc<MailStore>,
        work: Arc<WorkStore>,
        evidence: Arc<EvidenceMaker>,
        affected: Arc<Affected>,
    ) -> Self {
        Self {
            words: Arc::new(WordRules::new()),
            senders: Arc::new(SenderCheck::new(work.clone())),
            reader: Arc::new(SmallReader::new()),
            examples: Examples {
                store,
                work,
                evidence,
            },
            affected,
        }
    }

    /// What Q would do to mail like this one. `None` when it is gone.
    pub fn rehearse(&self, id: MessageId) -> Result<Option<Rehearsal>, Fault> {
        let _way = self.affected.make_way();
        let now = Utc::now();
        let triage = self.triage(self.examples.work.clone());
        let Some(meant) = self.examples.one(&triage, id)? else {
            return Ok(None);
        };
        if let Some(target) = newsletter_of(&meant) {
            return self
                .newsletter(&triage, target, &meant.facts, now)
                .map(Some);
        }
        let party = meant.facts.sender.party.clone();
        let ids = self.examples.of(&target_of(&party), now - WINDOW)?;
        let mut read = self.examples.read(&triage, &ids, |_| true)?;
        let key = &meant.evidence.key;
        if !read.ids.contains_key(key) {
            // An older one is an example as well: the user looks at it.
            read.ids.insert(key.clone(), id);
            read.examples.push(meant.clone());
        }
        self.texts(party, &meant, read, now).map(Some)
    }

    /// What "newsletters are quiet" would do.
    pub fn rehearse_every_newsletter(&self) -> Result<Rehearsal, Fault> {
        let _way = self.affected.make_way();
        let now = Utc::now();
        let triage = self.triage(self.examples.work.clone());
        let ids = self.examples.to_be_read(now - WINDOW)?;
        let read = self.examples.read(&triage, &ids, is_marked)?;
        let consent = Consent::Newsletter(Target::every_newsletter());
        self.issues(consent, String::new(), read, now)
    }

    /// The same text after the user changed what no mail may lack.
    pub fn try_again(
        &self,
        rehearsal: &Rehearsal,
        index: usize,
        text: ApprovedText,
    ) -> Result<Tried, Fault> {
        let mails = rehearsal.texts.get(index).into_iter();
        let own = mails.flat_map(|text| &text.mails).map(|mail| &mail.key);
        let party = rehearsal.party();
        let examples = &rehearsal.examples;
        self.try_text(party, text, own, examples, &rehearsal.ids, Utc::now())
    }

    fn newsletter(
        &self,
        triage: &Triage,
        target: Target,
        facts: &Facts,
        now: DateTime<Utc>,
    ) -> Result<Rehearsal, Fault> {
        let since = now - WINDOW;
        let mut ids = self.examples.of(&target_of(&facts.sender.party), since)?;
        if matches!(target, Target::Newsletter(_)) {
            // Several people may write to one list.
            ids.extend(self.examples.to_be_read(since)?);
        }
        let read = self.examples.read(triage, &ids, |example| {
            newsletter_of(example).as_ref() == Some(&target)
        })?;
        let who = facts.sender.name.clone();
        self.issues(Consent::Newsletter(target), who, read, now)
    }

    fn issues(
        &self,
        consent: Consent,
        who: String,
        read: Read,
        now: DateTime<Utc>,
    ) -> Result<Rehearsal, Fault> {
        let read_since = self.shortened(&read, now)?;
        let ids = Arc::new(read.ids);
        let mails = self.try_out(&consent, &read.examples, &ids, now)?;
        let mut texts: Vec<RehearsedText> = Vec::new();
        let mut places: HashMap<String, usize> = HashMap::new();
        for mail in mails {
            let place = *places.entry(mail.who.clone()).or_insert_with(|| {
                texts.push(RehearsedText {
                    label: mail.who.clone(),
                    proposed: None,
                    role: None,
                    mails: Vec::new(),
                    also: HashSet::new(),
                    is_meant: true,
                });
                texts.len() - 1
            });
            texts[place].mails.push(mail);
        }
        texts.sort_by_key(|text| std::cmp::Reverse(text.quiet()));
        let others = not_loaded(&read.unloaded, &ids);
        Ok(Rehearsal {
            consent,
            who,
            texts,
            others,
            already: 0,
            read_since,
            examples: Arc::default(),
            ids,
        })
    }

    fn texts(
        &self,
        party: Party,
        meant: &Example,
        read: Read,
        now: DateTime<Utc>,
    ) -> Result<Rehearsal, Fault> {
        let read_since = self.shortened(&read, now)?;
        let Read {
            examples,
            ids,
            unloaded,
        } = read;
        let preview = QuietPreview::new(self.examples.work.clone());
        let proposal = preview.propose(&party, &examples)?;
        let all = examples.len();
        let ids = Arc::new(ids);
        let examples: HashMap<_, _> = examples
            .into_iter()
            .map(|example| (example.evidence.key.clone(), example))
            .collect();
        let topic = meant.facts.state.as_ref().map(|notice| notice.topic);
        let is_person = matches!(meant.facts.sender.relation, Relation::KnownPerson { .. });
        let (mut texts, mut others) = (Vec::new(), Vec::new());
        for proposed in proposal.texts {
            let of_text = || proposed.messages.iter().filter_map(|key| examples.get(key));
            let tried = if proposed.hindrance.is_none_or(Hindrance::can_be_ticked) {
                let (text, own) = (proposed.text.clone(), proposed.messages.iter());
                self.try_text(Some(&party), text, own, &examples, &ids, now)?
            } else {
                let why = |it: &Example| proposed.hindrance.map(|why| Why::hindered(why, it));
                Tried {
                    mails: of_text().map(|it| mail(it, &ids, why(it))).collect(),
                    also: HashSet::new(),
                }
            };
            if is_person {
                // Nothing that the user agrees to makes a person quiet.
                others.extend(tried.mails.into_iter().map(|mail| RehearsedMail {
                    why: mail.why.or(Some(Why::FromPerson)),
                    ..mail
                }));
                continue;
            }
            let is_same_topic = of_text().next().is_some_and(|example| {
                topic.is_some() && example.facts.state.as_ref().map(|it| it.topic) == topic
            });
            texts.push(RehearsedText {
                label: proposed.text.label.clone(),
                role: proposed.text.state.map(|state| match state {
                    ServiceState::Trouble => Role::Start,
                    ServiceState::Normal => Role::End,
                }),
                is_meant: is_same_topic || proposed.messages.contains(&meant.evidence.key),
                mails: tried.mails,
                also: tried.also,
                proposed: Some(proposed),
            });
        }
        texts.sort_by_key(|text| !text.is_meant);
        others.extend(proposal.others.iter().filter_map(|kept| {
            let example = examples.get(&kept.message)?;
            Some(mail(example, &ids, Some(Why::hindered(kept.why, example))))
        }));
        let shown = texts.iter().map(|text| text.mails.len()).sum::<usize>() + others.len();
        others.extend(not_loaded(&unloaded, &ids));
        Ok(Rehearsal {
            consent: Consent::Texts(party, Vec::new()),
            who: meant.facts.sender.name.clone(),
            texts,
            others,
            already: all.saturating_sub(shown),
            read_since,
            examples: Arc::new(examples),
            ids,
        })
    }

    /// Since when mail was read, when that is not the whole time.
    fn shortened(&self, read: &Read, now: DateTime<Utc>) -> Result<Option<DateTime<Utc>>, Fault> {
        let dates = read.examples.iter().map(|it| it.evidence.seen_from());
        let oldest = dates.min();
        let accounts: HashSet<_> = read.ids.keys().map(MessageKey::account).collect();
        let mut since = oldest.filter(|_| read.examples.len() >= MOST);
        for account in accounts {
            let read_back = self.examples.work.read_back_to(account)?;
            since = since.max(read_back.or(oldest));
        }
        Ok(since.filter(|since| *since > now - WINDOW))
    }

    pub(in crate::app::triage) fn triage<L>(&self, ledger: Arc<L>) -> Triage
    where
        L: letter_attention::Ledger + letter_attention::Approvals + 'static,
    {
        let history = self.examples.work.clone();
        Triage::new(
            self.words.clone(),
            self.senders.clone(),
            history,
            ledger.clone(),
        )
        .with_approvals(ledger)
        .with_second_opinion(self.reader.clone())
    }
}

fn not_loaded(unloaded: &[Example], ids: &HashMap<MessageKey, MessageId>) -> Vec<RehearsedMail> {
    let mails = unloaded.iter();
    mails
        .map(|example| mail(example, ids, Some(Why::NotLoaded)))
        .collect()
}
