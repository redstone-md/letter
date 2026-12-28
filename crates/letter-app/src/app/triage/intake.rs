//! Takes a message through the rules, in the order that survives a crash.

use std::{
    collections::HashMap,
    error::Error,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{
    AlertBook, AlertLimit, AlertRequest, AlertSort, Case, CaseChange, CaseState, Evidence, History,
    Ledger, MessageKey, Placement, PortError, SenderCheck, Triage, WordRules, write_records,
};
use letter_mail::{
    AnalysisRecord, Intake, MailStore, MessageId, Origin, PendingMessage, is_disk_full,
};
use letter_work::WorkStore;

use super::{
    affected::Affected, comeback::Comeback, evidence::EvidenceMaker, kept::Keeper, stalled::Stalled,
};

/// The limit of alerts looks back so far.
const A_DAY: TimeDelta = TimeDelta::days(1);

/// Connects the mail store with the rules and the cases.
///
/// Every write may be repeated: cases and history know a message by its key,
/// alerts by their mark. So whatever a crash left out is made up for by the
/// same message going through once more.
pub struct TriageIntake {
    triage: Triage,
    evidence: Arc<EvidenceMaker>,
    work: Arc<WorkStore>,
    keeper: Arc<Keeper>,
    comeback: Arc<Comeback>,
    affected: Arc<Affected>,
    pub stalled: Stalled,
    /// The alerts of messages between `pending` and `placed`.
    wishes: Mutex<HashMap<MessageKey, AlertRequest>>,
}

impl TriageIntake {
    pub fn new(
        store: Arc<MailStore>,
        work: Arc<WorkStore>,
        evidence: Arc<EvidenceMaker>,
        comeback: Arc<Comeback>,
        affected: Arc<Affected>,
    ) -> Self {
        let triage = Triage::new(
            Arc::new(WordRules::new()),
            Arc::new(SenderCheck::new(work.clone())),
            work.clone(),
            work.clone(),
        );
        Self {
            triage,
            evidence,
            keeper: Arc::new(Keeper::new(store, work.clone())),
            comeback,
            affected,
            work,
            stalled: Stalled::default(),
            wishes: Mutex::default(),
        }
    }

    pub fn keeper(&self) -> &Arc<Keeper> {
        &self.keeper
    }

    fn wishes(&self) -> MutexGuard<'_, HashMap<MessageKey, AlertRequest>> {
        self.wishes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Only remembers what a message says about its sender and its text.
    /// Returns the mail that is judged differently for it.
    pub fn learn(&self, message: &PendingMessage) -> Result<Vec<MessageKey>, PortError> {
        let evidence = self.evidence.of(message)?;
        let facts = self.triage.read(&evidence)?;
        let seen = self
            .work
            .record(&self.triage.observation(&evidence, &facts))?;
        Ok(seen.affected)
    }

    /// What a message touches is judged at once when it is news, and after the
    /// first reading when it is old.
    fn touch(&self, keys: Vec<MessageKey>, origin: Origin) {
        match origin {
            Origin::New => self.affected.add_pressing(keys),
            Origin::History => self.affected.hold(keys),
            Origin::Again => self.affected.add(keys),
        }
    }

    /// Carries out what the message does to the cases. Other messages of a
    /// case that moved stand somewhere else from now on.
    fn change_cases(
        &self,
        evidence: &Evidence,
        placement: &Placement,
        now: DateTime<Utc>,
    ) -> Result<(), PortError> {
        let key = &evidence.key;
        let at = evidence.arrival.at.or(evidence.content.written_at);
        let before = match &placement.case {
            CaseChange::Update { case, .. } => self.work.case(*case)?,
            CaseChange::Open(_) | CaseChange::None => self.work.case_of(key)?,
        };
        let Some(id) = self.work.apply(key, at.unwrap_or(now), &placement.case)? else {
            return Ok(());
        };
        let Some(case) = self.work.case(id)? else {
            return Ok(());
        };
        self.comeback.case_moved(&case, now)?;
        if before.is_some_and(|before| before.state != case.state) {
            let others = case.messages.into_iter().filter(|other| other != key);
            self.affected.add(others);
        }
        Ok(())
    }

    /// Mail that is not new asks for attention only when it belongs to an open
    /// case of which nobody has heard yet, and calls at once only while its
    /// date lies ahead.
    fn late_alert(
        &self,
        mut request: AlertRequest,
        case: Option<&Case>,
        now: DateTime<Utc>,
    ) -> Result<Option<AlertRequest>, PortError> {
        let Some(case) = case.filter(|case| case.state == CaseState::NeedsMe) else {
            return Ok(None);
        };
        if !self.work.of_case(case.id)?.is_empty() {
            return Ok(None);
        }
        let due = case.content.due.as_ref().and_then(|due| due.at);
        if due.is_none_or(|due| due <= now) {
            request.sort = AlertSort::Digest;
        }
        Ok(Some(request))
    }
}

impl Intake for TriageIntake {
    fn rule_version(&self) -> u32 {
        Triage::RULE_VERSION
    }

    fn together(&self, analyse: &mut dyn FnMut()) -> Result<(), PortError> {
        self.work.together(analyse)
    }

    fn may_wait(&self, message: &PendingMessage) -> bool {
        self.evidence.may_wait(message)
    }

    fn pending(
        &self,
        message: &PendingMessage,
        origin: Origin,
    ) -> Result<AnalysisRecord, PortError> {
        if origin == Origin::History {
            self.affected.reads_history();
        }
        self.wishes().remove(&message.key);
        let now = Utc::now();
        let evidence = self.evidence.of(message)?;
        let facts = self.triage.read(&evidence)?;
        let placement = self.triage.place(&evidence, &facts)?;
        let seen = self
            .work
            .record(&self.triage.observation(&evidence, &facts))?;
        self.touch(seen.affected, origin);
        self.change_cases(&evidence, &placement, now)?;
        if message.outgoing {
            // An answer changes what the mail before it still asks for.
            self.touch(received(message), origin);
        } else {
            self.comeback.answered(&evidence, &placement, now)?;
            self.comeback.heard_from(&evidence, &facts, now)?;
        }
        self.keeper.follow(message, placement.place, now)?;
        let records = write_records(&facts, &placement).map_err(PortError::unavailable)?;
        if let Some(wish) = placement.alert {
            self.wishes().insert(message.key.clone(), wish);
        }
        Ok(AnalysisRecord {
            place: placement.place,
            rule_version: placement.rule_version,
            records,
        })
    }

    fn placed(
        &self,
        message: &PendingMessage,
        _: &AnalysisRecord,
        origin: Origin,
    ) -> Result<(), PortError> {
        let Some(mut request) = self.wishes().remove(&message.key) else {
            return Ok(());
        };
        let now = Utc::now();
        let case = self.work.case_of(&message.key)?;
        request.case = case.as_ref().map(|case| case.id);
        if origin != Origin::New {
            match self.late_alert(request, case.as_ref(), now)? {
                Some(late) => request = late,
                None => return Ok(()),
            }
        }
        // The limit looks at every alert of a day, which are many when spam pours
        // in. It says nothing about a digest or a confirmed sender.
        let is_limited = request.is_unconfirmed || request.is_from_stranger;
        if is_limited && request.sort != AlertSort::Digest {
            let today = self.work.unconfirmed_since(&request.party, now - A_DAY)?;
            request = AlertLimit::fit(request, &today);
        }
        self.work.request(now, &request).map(|_| ())
    }

    fn stalled(&self, id: MessageId, reason: &(dyn Error + 'static)) {
        self.stalled.add(id, is_disk_full(reason));
    }
}

fn received(message: &PendingMessage) -> Vec<MessageKey> {
    let others = message.thread.iter().filter(|other| !other.outgoing);
    others.map(|other| other.key.clone()).collect()
}
