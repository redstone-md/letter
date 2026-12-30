use letter_core::PortError;

use super::{IncidentWatch, LAST_ENDED};
use crate::{
    domain::cases::title,
    model::{
        case::CaseId,
        evidence::{Evidence, FoundIn},
        facts::Facts,
        finding::What,
        incident::{Broken, Incident, ServiceState, StateEvent, Stream},
        sender::Standing,
    },
};

impl IncidentWatch {
    /// Notes what a message reports, or takes back what an earlier reading
    /// found in it. Called for every message after its facts are known, new or
    /// not; repeating it changes nothing.
    ///
    /// Returns the case that this message settles, for `settle`: it tells of the trouble that
    /// ends here, and of no other that goes on. A flapping thing stays a case
    /// until the user is done with it, because its next end proves nothing.
    pub fn heard(&self, evidence: &Evidence, facts: &Facts) -> Result<Option<CaseId>, PortError> {
        let Some(event) = self.event(evidence, facts)? else {
            self.incidents.forget(&evidence.key)?;
            return Ok(None);
        };
        self.incidents.note(&event)?;
        if event.state == ServiceState::Trouble {
            return Ok(None);
        }
        let ended = self.incidents.ended(&event.stream, LAST_ENDED)?;
        let ends_here = |incident: &&Incident| incident.ended_at == Some(event.at);
        match ended.iter().find(ends_here) {
            Some(incident) => self.settled_with(incident),
            None => Ok(None),
        }
    }

    /// A state counts only from a proven sender: anybody could end an attack
    /// with a forged notice. A stranger who reports nothing but trouble is
    /// judged as a mail and not as a pattern, and so is a newsletter: "calls
    /// went down" is no trouble that anybody would ever report as over.
    fn event(&self, evidence: &Evidence, facts: &Facts) -> Result<Option<StateEvent>, PortError> {
        let sender = &facts.sender;
        let is_credible = !evidence.is_outgoing
            && evidence.found_in != FoundIn::Spam
            && sender.standing == Standing::Proven;
        let (Some(notice), true) = (&facts.state, is_credible) else {
            return Ok(None);
        };
        // The date of a sender may lie in the future. An end from there would
        // hide every trouble until then.
        let written_at = evidence.content.written_at;
        let written_at = written_at.filter(|_| notice.state == ServiceState::Trouble);
        let Some(at) = evidence.arrival.at.or(written_at) else {
            return Ok(None);
        };
        let is_heard = notice.state == ServiceState::Normal
            || sender.relation.is_known() && (!facts.is_bulk || names_mine(facts))
            || self.incidents.tells_ends(&sender.party, notice.topic)?;
        Ok(is_heard.then(|| StateEvent {
            message: evidence.key.clone(),
            stream: Stream {
                party: sender.party.clone(),
                topic: notice.topic,
                object: notice.object.clone(),
            },
            state: notice.state,
            at,
            who: match sender.name.as_str() {
                "" => sender.address.clone(),
                name => name.to_owned(),
            },
            title: title(&evidence.content),
        }))
    }

    fn settled_with(&self, ended: &Incident) -> Result<Option<CaseId>, PortError> {
        let Some(case) = self.incidents.told_in(&ended.started_by)? else {
            return Ok(None);
        };
        let Some(raised) = self.incidents.told_by(case)? else {
            return Ok(None);
        };
        let is_flapping = matches!(raised.why, Broken::Flapping { .. });
        if is_flapping || self.is_any_open(case)? {
            return Ok(None);
        }
        Ok(Some(case))
    }

    pub(super) fn is_any_open(&self, case: CaseId) -> Result<bool, PortError> {
        for incident in self.incidents.open()? {
            if self.incidents.told_in(&incident.started_by)? == Some(case) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

fn names_mine(facts: &Facts) -> bool {
    let mut findings = facts.text.findings.iter();
    findings.any(|finding| finding.counts && matches!(finding.what, What::Names(_)))
}
