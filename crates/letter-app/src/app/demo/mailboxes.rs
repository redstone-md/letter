//! The empty mailboxes of the demo, and what the user told about them.

use chrono::{DateTime, TimeDelta};
use letter_attention::{
    AnswerWay, History, Ledger, ObjectKind, Organisation, OrganisationId, OwnObject,
};
use letter_mail::{Failure, FailureKind, FolderHealth, FolderRole, HealthLog, RemoteCounts};

use super::{
    World,
    world::{IMPORTANT, UNIVERSITY},
};

impl World<'_> {
    pub(super) fn open_mailboxes(&self) -> anyhow::Result<()> {
        let work = &self.services.work;
        for account in &self.accounts {
            let is_refused = account.address == UNIVERSITY;
            for role in FolderRole::STANDARD {
                let name = role.as_str();
                let store = &self.services.store;
                let folder = store.save_folder(&account.id, name, name, role)?;
                let last_ok = if is_refused {
                    self.now - TimeDelta::days(239)
                } else {
                    self.now - TimeDelta::minutes(3)
                };
                let counts = RemoteCounts {
                    compared_at: Some(last_ok),
                    ..RemoteCounts::default()
                };
                store.save_remote_counts(folder, &counts)?;
                work.save(&FolderHealth {
                    account: account.id.clone(),
                    remote_name: name.to_owned(),
                    role,
                    last_ok: Some(last_ok),
                    failing_since: is_refused.then_some(last_ok),
                    failure: is_refused.then(|| Failure {
                        kind: FailureKind::PasswordRefused,
                        detail: "Invalid credentials".to_owned(),
                    }),
                    next_try: None,
                })?;
            }
            work.set_read_back_to(&account.id, DateTime::UNIX_EPOCH)?;
        }
        for (kind, value) in [
            (ObjectKind::Host, "web-1"),
            (ObjectKind::Host, "db-2"),
            (ObjectKind::Address, "192.0.2.14"),
            (ObjectKind::Domain, "atelier-sol.example"),
        ] {
            let value = value.to_owned();
            work.save_own_object(&OwnObject { kind, value })?;
        }
        for (name, domain) in IMPORTANT {
            work.save_organisation(&Organisation {
                id: OrganisationId::new(domain),
                name: name.to_owned(),
                domains: vec![domain.to_owned()],
                is_important: true,
                may_wake: false,
                sends_infrastructure: true,
                panel: (name == "Host Nord").then(|| format!("https://panel.{domain}")),
                answer_way: AnswerWay::Unknown,
            })?;
        }
        Ok(())
    }
}
