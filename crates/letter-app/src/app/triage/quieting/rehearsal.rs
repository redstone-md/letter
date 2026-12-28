//! Shows on the mail of the last 90 days what an agreement would have done.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use chrono::{DateTime, Utc};
use letter_attention::{
    Act, ApprovedText, Example, Facts, GateAnswer, Hindrance, History, MessageKey, Party, Place,
    QuietPreview, ReasonValue, SenderCheck, ServiceState, Target, Triage, WordRules,
};
use letter_mail::{MailStore, MessageId};
use letter_work::WorkStore;

use super::{
    Consent,
    examples::{Examples, MOST, Read, WINDOW, is_marked, newsletter_of, target_of},
    preview::{Rehearsal, RehearsedMail, RehearsedText, Role, Why},
    supposed::Supposed,
};
use crate::app::triage::{EvidenceMaker, Fault};

/// It blocks; run it away from the interface.
pub struct Rehearser {
    examples: Examples,
    words: Arc<WordRules>,
    senders: Arc<SenderCheck>,
}

impl Rehearser {
    pub fn new(store: Arc<MailStore>, work: Arc<WorkStore>, evidence: Arc<EvidenceMaker>) -> Self {
        Self {
            words: Arc::new(WordRules::new()),
            senders: Arc::new(SenderCheck::new(work.clone())),
            examples: Examples {
                store,
                work,
                evidence,
            },
        }
    }

    /// What Q would do to mail like this one. `None` when it is gone.
    pub fn rehearse(&self, id: MessageId) -> Result<Option<Rehearsal>, Fault> {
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
        let mut read = self.examples.read(&triage, ids, |_| true)?;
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
        let now = Utc::now();
        let triage = self.triage(self.examples.work.clone());
        let ids = self.examples.to_be_read(now - WINDOW)?;
        let read = self.examples.read(&triage, ids, is_marked)?;
        let consent = Consent::Newsletter(Target::every_newsletter());
        self.issues(consent, String::new(), read, now)
    }

    /// The same text after the user changed what no mail may lack.
    pub fn try_again(
        &self,
        rehearsal: &Rehearsal,
        index: usize,
        text: ApprovedText,
    ) -> Result<Vec<RehearsedMail>, Fault> {
        let Consent::Texts(party, _) = &rehearsal.consent else {
            return Ok(Vec::new());
        };
        let keys = rehearsal.texts.get(index);
        let keys = keys.into_iter().flat_map(|it| &it.mails);
        let examples = keys.filter_map(|mail| rehearsal.examples.get(&mail.key));
        let consent = Consent::Texts(party.clone(), vec![text]);
        self.try_out(&consent, examples, &rehearsal.ids, Utc::now())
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
        let read = self.examples.read(triage, ids, |example| {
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
                    is_meant: true,
                });
                texts.len() - 1
            });
            texts[place].mails.push(mail);
        }
        texts.sort_by_key(|text| std::cmp::Reverse(text.quiet()));
        Ok(Rehearsal {
            consent,
            who,
            texts,
            others: Vec::new(),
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
        let Read { examples, ids } = read;
        let preview = QuietPreview::new(self.examples.work.clone());
        let proposal = preview.propose(&party, &examples)?;
        let all = examples.len();
        let ids = Arc::new(ids);
        let examples: HashMap<_, _> = examples
            .into_iter()
            .map(|example| (example.evidence.key.clone(), example))
            .collect();
        let topic = meant.facts.state.as_ref().map(|notice| notice.topic);
        let mut texts = Vec::new();
        for proposed in proposal.texts {
            let of_text = || proposed.messages.iter().filter_map(|key| examples.get(key));
            let consent = Consent::Texts(party.clone(), vec![proposed.text.clone()]);
            let mails = if proposed.hindrance.is_none_or(Hindrance::can_be_ticked) {
                self.try_out(&consent, of_text(), &ids, now)?
            } else {
                let why = proposed.hindrance.map(Why::Hindrance);
                of_text().map(|it| mail(it, &ids, why)).collect()
            };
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
                mails,
                proposed: Some(proposed),
            });
        }
        texts.sort_by_key(|text| !text.is_meant);
        let others: Vec<_> = proposal
            .others
            .iter()
            .filter_map(|kept| {
                let why = Some(Why::Hindrance(kept.why));
                Some(mail(examples.get(&kept.message)?, &ids, why))
            })
            .collect();
        let shown = texts.iter().map(|text| text.mails.len()).sum::<usize>() + others.len();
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

    /// Asks the rules themselves, as if the user had agreed already.
    fn try_out<'a>(
        &self,
        consent: &Consent,
        examples: impl IntoIterator<Item = &'a Example>,
        ids: &HashMap<MessageKey, MessageId>,
        now: DateTime<Utc>,
    ) -> Result<Vec<RehearsedMail>, Fault> {
        let work = self.examples.work.clone();
        let supposed = Arc::new(Supposed::new(work, consent.clone(), now));
        let triage = self.triage(supposed);
        let mut mails = Vec::new();
        for example in examples {
            let placement = triage.place(&example.evidence, &example.facts)?;
            let you_decided = |reason: &letter_attention::Reason| matches!(&reason.value, ReasonValue::YouDecided { act, .. } if *act != Act::Quiet);
            let why = match (placement.place, placement.gate) {
                (Place::Quiet, _) => None,
                (Place::NeedsMe, _) => Some(Why::NeedsYou),
                (_, Some(GateAnswer::Refused(proof))) => Some(Why::Proof(proof)),
                _ if placement.reasons.iter().any(you_decided) => Some(Why::YouDecided),
                _ => Some(Why::NotOnlyToRead),
            };
            mails.push(mail(example, ids, why));
        }
        Ok(mails)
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

    fn triage<L>(&self, ledger: Arc<L>) -> Triage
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
    }
}

fn mail(
    example: &Example,
    ids: &HashMap<MessageKey, MessageId>,
    why: Option<Why>,
) -> RehearsedMail {
    let key = example.evidence.key.clone();
    let sender = &example.facts.sender;
    let who = [&sender.name, &sender.address];
    RehearsedMail {
        id: ids.get(&key).copied().unwrap_or(MessageId(0)),
        key,
        who: who
            .into_iter()
            .find(|it| !it.is_empty())
            .cloned()
            .unwrap_or_default(),
        subject: example.evidence.content.subject.clone(),
        at: example.evidence.seen_from(),
        why,
    }
}
