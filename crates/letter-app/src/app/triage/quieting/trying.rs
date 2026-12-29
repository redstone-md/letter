//! Asks the rules themselves what they would do after an agreement.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use chrono::{DateTime, Utc};
use letter_attention::{
    Act, ApprovedText, Example, GateAnswer, MessageKey, Party, Place, PortError, ReasonValue,
};
use letter_mail::MessageId;

use super::{
    Consent,
    preview::{RehearsedMail, Tried, Why},
    rehearsal::Rehearser,
    supposed::Supposed,
};
use crate::app::triage::Fault;

impl Rehearser {
    /// The mails of a text, and those of other texts that it covers too.
    pub(super) fn try_text<'a>(
        &self,
        party: Option<&Party>,
        text: ApprovedText,
        own: impl Iterator<Item = &'a MessageKey>,
        examples: &HashMap<MessageKey, Example>,
        ids: &HashMap<MessageKey, MessageId>,
        now: DateTime<Utc>,
    ) -> Result<Tried, Fault> {
        let own: Vec<_> = own.collect();
        let known: HashSet<_> = own.iter().copied().collect();
        let others = examples
            .values()
            .filter(|it| !known.contains(&it.evidence.key) && text.covers(&it.facts));
        let others: Vec<_> = others.collect();
        let party = party.cloned();
        let Some(party) = party else {
            return Err(PortError::NotFound("the sender".into()).into());
        };
        let consent = Consent::Texts(party, vec![text]);
        let own = own.into_iter().filter_map(|key| examples.get(key));
        let mails = self.try_out(&consent, own, ids, now)?;
        let also = self.try_out(&consent, others, ids, now)?.into_iter();
        let also = also.filter(|mail| mail.why.is_none());
        Ok(Tried {
            mails,
            also: also.map(|mail| mail.key).collect(),
        })
    }

    /// Asks the rules themselves, as if the user had agreed already.
    pub(super) fn try_out<'a>(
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
                (_, Some(GateAnswer::Refused(proof))) => Some(Why::refused(proof, example)),
                _ if placement.reasons.iter().any(you_decided) => Some(Why::YouDecided),
                _ => Some(Why::NotOnlyToRead),
            };
            mails.push(mail(example, ids, why));
        }
        Ok(mails)
    }
}

pub(super) fn mail(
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
