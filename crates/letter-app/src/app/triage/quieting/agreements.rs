//! Which agreement keeps a mail quiet now, and how it is taken back.

use std::sync::PoisonError;

use chrono::{DateTime, Utc};
use letter_attention::{
    Act, Approvals, DecidedBy, Decision, DecisionId, GateAnswer, History, Ledger, MessageKey,
    NewApproval, NewDecision, Party, ReasonValue, Target, read_records,
};
use letter_mail::MessageId;

use super::{Consent, examples::target_of};
use crate::app::triage::{Decisions, Fault, kept_target, reach::Reach, repair::Repair};

/// Keys that are asked for at once.
const PAGE: usize = 500;

/// What the user agreed to, and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agreement {
    pub decision: DecisionId,
    pub at: DateTime<Utc>,
    pub consent: Consent,
    pub trial_until: Option<DateTime<Utc>>,
}

impl Decisions {
    /// Writes the agreement down. The mail it reaches is judged again soon
    /// after: a text may reach thousands of mails, and the user does not wait.
    /// Until `trial_until` nothing becomes quiet.
    pub fn agree(
        &self,
        consent: &Consent,
        trial_until: Option<DateTime<Utc>>,
    ) -> Result<DecisionId, Fault> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Utc::now();
        let id = match consent {
            Consent::Texts(party, texts) => self.work.approve(
                now,
                &NewApproval {
                    by: DecidedBy::You,
                    act: Act::Quiet,
                    party: party.clone(),
                    texts: texts.clone(),
                    trial_until,
                },
            )?,
            Consent::Newsletter(target) => self.work.decide(
                now,
                &NewDecision {
                    by: DecidedBy::You,
                    act: Act::Quiet,
                    target: target.clone(),
                },
            )?,
        };
        if let Err(error) = self.judge_consent_again(consent, now - Repair::RULES_REACH) {
            tracing::warn!(%error, "an agreement stands and its mail waits to be judged again");
        }
        Ok(id)
    }

    /// Judges everything again that the agreement keeps quiet or could. An
    /// approved text also covers mail with other wordings than the examples
    /// had, so the newer mail of its sender is looked at as a whole.
    fn judge_consent_again(&self, consent: &Consent, since: DateTime<Utc>) -> Result<(), Fault> {
        match consent {
            Consent::Texts(party, texts) => {
                self.judge_party_since(party, since)?;
                // What comes last is judged first, so the mails that the user
                // has just agreed about do not wait behind their sender.
                let keys = texts.iter().flat_map(|text| text.keys.clone());
                self.judge_again(&Target::Text(keys.collect()), Utc::now())
            }
            Consent::Newsletter(target) => match self.reached(target)? {
                Some(keys) => {
                    self.repair.soon(keys);
                    Ok(())
                }
                None => self.repair.judge_since(since),
            },
        }
    }

    pub(in crate::app::triage) fn judge_party_since(
        &self,
        party: &Party,
        since: DateTime<Utc>,
    ) -> Result<(), Fault> {
        let target = target_of(party);
        let mut keys: Vec<MessageKey> = Vec::new();
        loop {
            let page = self.work.messages_of(&target, keys.last(), PAGE)?;
            let page = page.unwrap_or_default();
            let is_last = page.len() < PAGE;
            let oldest = page.last().map(|key| self.store.ids_of(key)).transpose()?;
            let oldest = oldest.and_then(|ids| ids.first().copied());
            keys.extend(page);
            if is_last || oldest.is_some_and(|id| id < MessageId::first_of(since)) {
                self.repair.soon(keys);
                return Ok(());
            }
        }
    }

    /// What a line of the journal agreed to, while it stands.
    pub(in crate::app::triage) fn agreement_in(
        &self,
        line: &Decision,
    ) -> Result<Option<Agreement>, Fault> {
        if line.content.act != Act::Quiet || line.undone_at.is_some() {
            return Ok(None);
        }
        let newsletter = |target: &Target| Agreement {
            decision: line.id,
            at: line.at,
            consent: Consent::Newsletter(target.clone()),
            trial_until: None,
        };
        match &line.content.target {
            Target::Text(_) => self.agreement_to_texts(line.id),
            target => Ok(Some(newsletter(target))),
        }
    }

    /// `None` as well for a trial that is over.
    fn agreement_to_texts(&self, id: DecisionId) -> Result<Option<Agreement>, Fault> {
        let mut texts = Vec::new();
        let mut found = None;
        for approval in self.work.approvals(Utc::now())? {
            if approval.decision == id && approval.act == Act::Quiet {
                texts.push(approval.text);
                found = Some((approval.at, approval.party, approval.trial_until));
            }
        }
        Ok(found.map(|(at, party, trial_until)| Agreement {
            decision: id,
            at,
            consent: Consent::Texts(party, texts),
            trial_until,
        }))
    }

    /// The agreement that keeps this mail quiet, or would after a trial.
    pub fn agreement_of(&self, id: MessageId) -> Result<Option<Agreement>, Fault> {
        let stored = read_records(&self.store.facts(id)?);
        match stored.gate {
            Some(GateAnswer::Quiet(approval) | GateAnswer::WouldBeQuiet(approval)) => {
                let approvals = self.work.approvals(Utc::now())?;
                let approval = approvals.into_iter().find(|it| it.id == approval);
                approval.map_or(Ok(None), |approval| {
                    self.agreement_to_texts(approval.decision)
                })
            }
            Some(GateAnswer::QuietBulk) => {
                let content = self.store.content(id)?;
                let address = stored.facts.map(|facts| facts.sender.address);
                let own = [
                    content.bulk.list_id.map(Target::Newsletter),
                    address.map(Target::Sender),
                    Some(Target::every_newsletter()),
                ];
                // The reason names the moment of the decision that spoke.
                let at = stored.reasons.iter().find_map(|reason| match reason.value {
                    ReasonValue::YouDecided { at, .. } => Some(at),
                    _ => None,
                });
                for target in own.into_iter().flatten() {
                    if let Some(agreement) = self.agreement_about(target)?
                        && at.is_none_or(|at| at == agreement.at)
                    {
                        return Ok(Some(agreement));
                    }
                }
                Ok(None)
            }
            Some(GateAnswer::Refused(_)) | None => Ok(None),
        }
    }

    /// The agreement that speaks of this mail, whatever the mail was judged to
    /// be, while no later word of the user keeps it in sight.
    pub fn agreement_for(&self, id: MessageId) -> Result<Option<Agreement>, Fault> {
        let Some(reach) = Reach::of(&self.store, id)? else {
            return Ok(None);
        };
        let mut targets = reach.every();
        targets.extend(self.store.content(id)?.bulk.list_id.map(Target::Newsletter));
        targets.extend(reach.address().map(|address| kept_target(&address)));
        let mut last: Option<(DateTime<Utc>, Option<Agreement>)> = None;
        let mut hear = |at, agreement| {
            if last.as_ref().is_none_or(|(before, _)| *before < at) {
                last = Some((at, agreement));
            }
        };
        for target in targets {
            let Some(decision) = self.work.decision(&target)? else {
                continue;
            };
            match decision.content.act {
                Act::Quiet => hear(decision.at, self.agreement_about(target)?),
                Act::StayVisible => hear(decision.at, None),
                _ => {}
            }
        }
        if let Some(Target::Text(keys)) = reach.text() {
            for approval in self.work.approvals_of(reach.party(), Utc::now())? {
                if approval.text.keys.iter().any(|key| keys.contains(key)) {
                    let is_quiet = approval.act == Act::Quiet;
                    let agreement = is_quiet.then(|| self.agreement_to_texts(approval.decision));
                    hear(approval.at, agreement.transpose()?.flatten());
                }
            }
        }
        match last {
            Some((_, agreement)) => Ok(agreement),
            None if reach.is_bulk() => self.agreement_about(Target::every_newsletter()),
            None => Ok(None),
        }
    }

    /// The agreement about one newsletter, or about all of them.
    pub fn agreement_about(&self, target: Target) -> Result<Option<Agreement>, Fault> {
        let decision = self.work.decision(&target)?;
        let decision = decision.filter(|decision| decision.content.act == Act::Quiet);
        Ok(decision.map(|decision| Agreement {
            decision: decision.id,
            at: decision.at,
            consent: Consent::Newsletter(target),
            trial_until: None,
        }))
    }

    /// Whether the consent to all newsletters goes on keeping quiet what this
    /// agreement was about.
    pub fn outlives(&self, ended: &Agreement) -> Result<bool, Fault> {
        let every = Target::every_newsletter();
        Ok(match &ended.consent {
            Consent::Newsletter(target) if *target != every => {
                self.agreement_about(every)?.is_some()
            }
            _ => false,
        })
    }

    /// Looks at everything again that an agreement kept quiet until now.
    pub(in crate::app::triage) fn follow_withdrawal(
        &self,
        agreement: &Agreement,
        now: DateTime<Utc>,
    ) -> Result<(), Fault> {
        let since = agreement.at.min(now) - Repair::RULES_REACH;
        self.judge_consent_again(&agreement.consent, since)
    }
}
