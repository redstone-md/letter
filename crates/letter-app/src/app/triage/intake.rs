//! Takes a message through the rules, in the order that survives a crash.

use std::{
    error::Error,
    sync::{Arc, Mutex, PoisonError},
};

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{
    AlertBook, AlertLimit, AlertRequest, AlertSort, Case, CaseChange, CaseState, Evidence, History,
    Ledger, MessageKey, Placement, PortError, SenderCheck, SmallReader, Triage, WordRules,
    write_records,
};
use letter_mail::{
    AnalysisRecord, Correspondence, FolderRole, Intake, MailStore, MessageId, Origin,
    PendingMessage, People, is_disk_full,
};
use letter_work::WorkStore;

use super::{
    affected::Affected, comeback::Comeback, evidence::EvidenceMaker, kept::Keeper,
    stalled::Stalled, troubles::Troubles,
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
    troubles: Arc<Troubles>,
    /// From `pending` to `placed`. Messages are placed one after another.
    wish: Mutex<Option<AlertRequest>>,
}

impl TriageIntake {
    pub fn new(
        store: Arc<MailStore>,
        work: Arc<WorkStore>,
        evidence: Arc<EvidenceMaker>,
        comeback: Arc<Comeback>,
        affected: Arc<Affected>,
        troubles: Arc<Troubles>,
    ) -> Self {
        let triage = Triage::new(
            Arc::new(WordRules::new()),
            Arc::new(SenderCheck::new(work.clone())),
            work.clone(),
            work.clone(),
        )
        .with_approvals(work.clone())
        .with_second_opinion(Arc::new(SmallReader::new()));
        Self {
            triage,
            evidence,
            keeper: Arc::new(Keeper::new(store, work.clone())),
            comeback,
            affected,
            troubles,
            work,
            stalled: Stalled::default(),
            wish: Mutex::default(),
        }
    }

    pub fn keeper(&self) -> &Arc<Keeper> {
        &self.keeper
    }

    fn set_wish(&self, wish: Option<AlertRequest>) -> Option<AlertRequest> {
        let mut standing = self.wish.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut *standing, wish)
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

    /// Fills the address book, which completes recipients. It only helps with
    /// typing, so a mail finds its place without it.
    fn learn_people(&self, message: &PendingMessage, evidence: &Evidence, now: DateTime<Utc>) {
        let mut senders = message.content.from.iter();
        let is_own = senders.any(|sender| {
            let own = &evidence.receiver.own_addresses;
            own.iter().any(|address| address.matches(&sender.email))
        });
        let is_wanted = message.outgoing || !(is_own || message.role == FolderRole::Spam);
        let content = &message.content;
        let letter = Correspondence {
            account: message.key.account(),
            content,
            is_outgoing: message.outgoing,
            at: message.arrival.at.or(content.written_at).unwrap_or(now),
        };
        if is_wanted && let Err(error) = People::learn(self.work.as_ref(), &letter) {
            tracing::warn!(%error, "the address book did not learn from a mail");
        }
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

    fn pending(&self, message: &PendingMessage, _: Origin) -> Result<AnalysisRecord, PortError> {
        self.set_wish(None);
        let now = Utc::now();
        let evidence = self.evidence.of(message)?;
        let facts = self.triage.read(&evidence)?;
        let placement = self.triage.place(&evidence, &facts)?;
        let seen = self
            .work
            .record(&self.triage.observation(&evidence, &facts))?;
        self.affected.add(seen.affected);
        self.change_cases(&evidence, &placement, now)?;
        self.troubles.heard(&evidence, &facts, now)?;
        self.learn_people(message, &evidence, now);
        if message.outgoing {
            // An answer changes what the mail before it still asks for.
            self.affected.add(received(message));
        } else {
            self.comeback.answered(&evidence, &placement, now)?;
            self.comeback.heard_from(&evidence, &facts, now)?;
        }
        self.keeper.follow(message, placement.place, now)?;
        let records = write_records(&facts, &placement).map_err(PortError::unavailable)?;
        self.set_wish(placement.alert);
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
        let Some(mut request) = self.set_wish(None) else {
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
