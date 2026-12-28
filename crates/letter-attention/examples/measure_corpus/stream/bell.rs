//! Notifications as the user hears them: held at night, collected by day
//! (specification 12). Nobody opens anything, so nothing stops by itself.

use std::collections::{BTreeSet, HashSet};

use chrono::{DateTime, Days, NaiveTime, TimeDelta, TimeZone, Utc};
use letter_attention::{Alert, AlertBook, AlertCause, AlertSort, Case, CaseId, CaseState, Ledger};

use super::{Fault, ZONE, desk::Desk};

const COLLECTED: TimeDelta = TimeDelta::minutes(10);
const AN_HOUR: TimeDelta = TimeDelta::hours(1);
const CODE_LIFE: TimeDelta = TimeDelta::minutes(30);
/// Alerts at once within an hour; more are told together.
const MOST: usize = 5;
const EVENING: u32 = 22;
const MORNING: u32 = 8;

/// One notification on the screen.
pub struct Told {
    pub at: DateTime<Utc>,
    /// The mails that asked for it.
    pub mails: Vec<usize>,
    /// Repeated after ten minutes, because nobody opened it.
    pub is_repeated: bool,
}

#[derive(Default)]
pub struct Bell {
    /// When to look at the book of alerts again.
    pub looks: BTreeSet<DateTime<Utc>>,
    pub told: Vec<Told>,
    at_once: Vec<DateTime<Utc>>,
    last_bundle: Option<DateTime<Utc>>,
    /// Cases that rang in the night before a morning.
    woke: HashSet<(CaseId, DateTime<Utc>)>,
}

impl Bell {
    /// Tells what is to be told at this moment.
    pub fn look(&mut self, now: DateTime<Utc>, desk: &Desk) -> Result<(), Fault> {
        let mut due = Vec::new();
        for alert in AlertBook::due(desk.work.as_ref())? {
            let case = alert
                .request
                .case
                .map(|id| desk.work.case(id))
                .transpose()?;
            let case = case
                .flatten()
                .filter(|case| case.state == CaseState::NeedsMe);
            if still_asks(&alert, case.as_ref(), now, desk) {
                due.push((alert, case));
            } else {
                desk.work.dropped(alert.id)?;
            }
        }
        if due.is_empty() {
            return Ok(());
        }
        if let Some(morning) = morning_after(now) {
            self.looks.insert(morning);
            due.retain(|(_, case)| {
                case.as_ref()
                    .is_some_and(|case| ends_before(case, now, morning + AN_HOUR))
            });
            for group in by_case(due) {
                let case = group[0].request.case;
                if case.is_some_and(|case| self.woke.insert((case, morning))) {
                    self.tell(&group, now, true, desk)?;
                }
            }
            return Ok(());
        }
        let due = due.into_iter().map(|(alert, _)| alert);
        let (codes, due): (Vec<_>, Vec<_>) =
            due.partition(|alert| alert.request.cause == AlertCause::Code);
        for code in codes {
            self.tell(&[code], now, false, desk)?;
        }
        let morning = moment(now, 0, MORNING);
        let (held, fresh): (Vec<_>, Vec<_>) =
            due.into_iter().partition(|it| it.requested_at < morning);
        if !held.is_empty() {
            let is_urgent = held.iter().any(is_at_once);
            self.tell(&held, now, is_urgent, desk)?;
        }
        let (urgent, collected): (Vec<_>, Vec<_>) = fresh.into_iter().partition(is_at_once);
        self.tell_urgent(urgent, now, desk)?;
        let oldest = collected.iter().map(|alert| alert.requested_at).min();
        match oldest.map(|oldest| oldest + COLLECTED) {
            Some(ripe) if ripe <= now => self.tell(&collected, now, false, desk)?,
            Some(ripe) => {
                self.looks.insert(ripe);
            }
            None => {}
        }
        Ok(())
    }

    fn tell_urgent(
        &mut self,
        urgent: Vec<Alert>,
        now: DateTime<Utc>,
        desk: &Desk,
    ) -> Result<(), Fault> {
        if urgent.is_empty() {
            return Ok(());
        }
        self.at_once.retain(|at| *at + AN_HOUR > now);
        let groups = by_case(urgent.iter().cloned().map(|alert| (alert, None)).collect());
        if self.at_once.len() + groups.len() <= MOST {
            for group in groups {
                self.at_once.push(now);
                self.tell(&group, now, true, desk)?;
            }
            return Ok(());
        }
        match self.last_bundle.map(|last| last + COLLECTED) {
            Some(next) if next > now => {
                self.looks.insert(next);
            }
            _ => {
                self.last_bundle = Some(now);
                self.tell(&urgent, now, true, desk)?;
            }
        }
        Ok(())
    }

    fn tell(
        &mut self,
        alerts: &[Alert],
        now: DateTime<Utc>,
        is_repeated: bool,
        desk: &Desk,
    ) -> Result<(), Fault> {
        for alert in alerts {
            desk.work.posted(alert.id, now)?;
        }
        let mails = alerts
            .iter()
            .filter_map(|alert| desk.number(&alert.request.message));
        self.told.push(Told {
            at: now,
            mails: mails.collect(),
            is_repeated,
        });
        Ok(())
    }
}

/// The hour of the day where the user is, so many days after `now`.
pub fn moment(now: DateTime<Utc>, days: u64, hour: u32) -> DateTime<Utc> {
    let day = now.with_timezone(&ZONE).date_naive() + Days::new(days);
    let time = NaiveTime::from_hms_opt(hour, 0, 0).expect("a full hour");
    let local = ZONE.from_local_datetime(&day.and_time(time)).earliest();
    local.expect("no clock changes at this hour").to_utc()
}

/// When the quiet hours end that this moment lies in.
fn morning_after(now: DateTime<Utc>) -> Option<DateTime<Utc>> {
    let morning = moment(now, 0, MORNING);
    if now < morning {
        Some(morning)
    } else {
        (now >= moment(now, 0, EVENING)).then(|| moment(now, 1, MORNING))
    }
}

fn is_at_once(alert: &Alert) -> bool {
    alert.request.sort == AlertSort::AtOnce
}

fn ends_before(case: &Case, now: DateTime<Utc>, limit: DateTime<Utc>) -> bool {
    let due = case.content.due.as_ref().and_then(|due| due.at);
    due.is_some_and(|due| due > now && due <= limit)
}

fn still_asks(alert: &Alert, case: Option<&Case>, now: DateTime<Utc>, desk: &Desk) -> bool {
    if alert.request.cause == AlertCause::Code {
        return now - alert.requested_at < CODE_LIFE;
    }
    if alert.request.case.is_some() {
        return case.is_some();
    }
    desk.number(&alert.request.message)
        .is_none_or(|at| desk.is_open(at))
}

/// Alerts of one case are one matter; every other alert is its own.
fn by_case(alerts: Vec<(Alert, Option<Case>)>) -> Vec<Vec<Alert>> {
    let mut groups: Vec<Vec<Alert>> = Vec::new();
    for (alert, _) in alerts {
        let case = alert.request.case;
        let known = groups
            .iter_mut()
            .find(|group| case.is_some() && group[0].request.case == case);
        match known {
            Some(group) => group.push(alert),
            None => groups.push(vec![alert]),
        }
    }
    groups
}
