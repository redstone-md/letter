use std::{collections::HashMap, sync::Mutex};

use chrono::NaiveDate;
use letter_core::{AccountId, Place, PortError};
use letter_mail::{
    AnalysisRecord, DailyTraffic, FolderHealth, HealthLog, Intake, MailboxSpace, Origin,
    PendingMessage, Progress, SyncEvent, SyncObserver,
};

/// Health as `work.db` keeps it, for the time of a test.
#[derive(Default)]
pub struct MemoryHealth {
    folders: Mutex<HashMap<String, FolderHealth>>,
    traffic: Mutex<HashMap<NaiveDate, u64>>,
    space: Mutex<Option<MailboxSpace>>,
}

impl MemoryHealth {
    pub fn all(&self) -> Vec<FolderHealth> {
        let folders = self.folders.lock().expect("the folders");
        folders.values().cloned().collect()
    }

    pub fn of(&self, folder: &str) -> Option<FolderHealth> {
        let folders = self.folders.lock().expect("the folders");
        folders.get(folder).cloned()
    }
}

impl HealthLog for MemoryHealth {
    fn save(&self, health: &FolderHealth) -> Result<(), PortError> {
        let mut folders = self.folders.lock().expect("the folders");
        folders.insert(health.remote_name.clone(), health.clone());
        Ok(())
    }

    fn folders(&self, _: &AccountId) -> Result<Vec<FolderHealth>, PortError> {
        Ok(self.all())
    }

    fn forget(&self, _: &AccountId, remote_name: &str) -> Result<(), PortError> {
        self.folders
            .lock()
            .expect("the folders")
            .remove(remote_name);
        Ok(())
    }

    fn add_traffic(&self, traffic: &DailyTraffic) -> Result<u64, PortError> {
        let mut days = self.traffic.lock().expect("the traffic");
        let total = days.entry(traffic.day).or_default();
        *total += traffic.bytes;
        Ok(*total)
    }

    fn traffic(&self, _: &AccountId, day: NaiveDate) -> Result<u64, PortError> {
        let days = self.traffic.lock().expect("the traffic");
        Ok(days.get(&day).copied().unwrap_or_default())
    }

    fn save_space(&self, _: &AccountId, space: &MailboxSpace) -> Result<(), PortError> {
        *self.space.lock().expect("the space") = Some(*space);
        Ok(())
    }

    fn space(&self, _: &AccountId) -> Result<Option<MailboxSpace>, PortError> {
        Ok(*self.space.lock().expect("the space"))
    }
}

/// Everything a synchronisation told.
#[derive(Default)]
pub struct Events(Mutex<Vec<SyncEvent>>);

impl Events {
    pub fn count(&self, is_wanted: impl Fn(&SyncEvent) -> bool) -> usize {
        let events = self.0.lock().expect("the events");
        events.iter().filter(|event| is_wanted(event)).count()
    }

    /// What was said last about history.
    pub fn progress(&self) -> Option<Progress> {
        let events = self.0.lock().expect("the events");
        events.iter().rev().find_map(|event| match event {
            SyncEvent::Progress { progress, .. } => Some(*progress),
            _ => None,
        })
    }

    /// Whether the history of so many messages was read to its end.
    pub fn is_over(&self, total: u64) -> bool {
        let is_whole = |it: Progress| it.is_over && (it.read, it.total) == (total, total);
        self.progress().is_some_and(is_whole)
    }
}

impl SyncObserver for Events {
    fn observe(&self, event: SyncEvent) {
        self.0.lock().expect("the events").push(event);
    }
}

/// Leaves mail in Unclear and remembers why it was placed.
#[derive(Default)]
pub struct Origins(Mutex<Vec<(String, Origin)>>);

impl Origins {
    /// Why messages with this subject were placed, in order.
    pub fn of(&self, subject: &str) -> Vec<Origin> {
        let origins = self.0.lock().expect("the origins");
        let wanted = origins.iter().filter(|(placed, _)| placed == subject);
        wanted.map(|(_, origin)| *origin).collect()
    }
}

impl Intake for Origins {
    fn rule_version(&self) -> u32 {
        1
    }

    fn pending(
        &self,
        message: &PendingMessage,
        origin: Origin,
    ) -> Result<AnalysisRecord, PortError> {
        let mut origins = self.0.lock().expect("the origins");
        origins.push((message.content.subject.clone(), origin));
        Ok(AnalysisRecord {
            place: Place::Unclear,
            rule_version: 1,
            records: Vec::new(),
        })
    }
}
