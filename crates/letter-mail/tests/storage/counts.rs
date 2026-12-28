//! Totals that triggers keep, against a recount of the lists.

use std::collections::{HashMap, HashSet};

use crate::mailbox::{Mailbox, mail, minutes_ago};
use chrono::DateTime;
use letter_core::Place;
use letter_mail::{FolderId, FolderRole, MailScope, MessageSummary, RemoteCounts};

const ROLES: [FolderRole; 5] = [
    FolderRole::Inbox,
    FolderRole::Archive,
    FolderRole::Spam,
    FolderRole::Trash,
    FolderRole::Drafts,
];

/// Repeatable numbers without a crate for them.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % sides
    }
}

struct Ledger<'a> {
    mailbox: &'a Mailbox,
    folders: Vec<FolderId>,
}

impl Ledger<'_> {
    fn rows(&self) -> Vec<MessageSummary> {
        let rows = self.folders.iter().flat_map(|folder| {
            let scope = MailScope::Folder(*folder);
            self.mailbox.store.list(&scope, 1000).expect("a list")
        });
        rows.collect()
    }

    fn check(&self) {
        let store = &self.mailbox.store;
        let rows = self.rows();
        let folders = store.folders(None).expect("folders");
        let role = |id| folders.iter().find(|f| f.id == id).map(|f| f.role);
        for coverage in store.coverage(&self.mailbox.account).expect("coverage") {
            let here = rows.iter().filter(|row| row.folder == coverage.folder);
            let unread = here.clone().filter(|row| !row.state.seen).count();
            let folder = folders.iter().find(|f| f.id == coverage.folder);
            assert_eq!(folder.map(|f| f.unread as usize), Some(unread));
            let synced = here.filter(|row| row.state.uid.is_some()).count();
            assert_eq!(coverage.local, synced as u64);
        }

        let hidden = [FolderRole::Trash, FolderRole::Drafts].map(Some);
        let visible: HashSet<_> = rows
            .iter()
            .filter(|row| !hidden.contains(&role(row.folder)))
            .map(|row| row.key.clone())
            .collect();
        let mut listed = Vec::new();
        for count in store.place_counts(None).expect("counts") {
            let scope = MailScope::Place {
                account: Some(self.mailbox.account.clone()),
                place: count.place,
            };
            let rows = store.list(&scope, 1000).expect("a list");
            let unread = rows.iter().filter(|row| !row.state.seen).count();
            assert_eq!(
                (count.total, count.unread),
                (rows.len() as u64, unread as u64)
            );
            listed.extend(rows.into_iter().map(|row| row.key));
        }
        // Every message stands in exactly one place.
        assert_eq!(listed.len(), visible.len());
        assert_eq!(store.received().ok(), Some(visible.len() as u64));
        assert_eq!(listed.into_iter().collect::<HashSet<_>>(), visible);
        // One by one they are as many as the totals say.
        let arrivals = store.arrivals_since(DateTime::UNIX_EPOCH).expect("them");
        assert!(arrivals.is_sorted_by_key(|arrival| arrival.at));
        for count in store.place_counts(None).expect("counts") {
            let here = arrivals.iter().filter(|mail| mail.place == count.place);
            assert_eq!(here.count() as u64, count.total);
        }

        let moment = minutes_ago(20);
        let scope = MailScope::Unread {
            account: Some(self.mailbox.account.clone()),
            before: moment,
        };
        let older = store.list(&scope, 1000).expect("a list");
        let at = |row: &MessageSummary| row.arrival.at.unwrap_or(row.sent_at);
        assert!(older.iter().all(|row| {
            !row.state.seen
                && row.place != Place::Spam
                && at(row) < moment
                && store
                    .unread_since(&row.key)
                    .is_ok_and(|at| at < Some(moment))
        }));
        let counts = store.unread_before(moment).expect("counts");
        let count = counts.get(&self.mailbox.account).copied();
        assert_eq!(count.unwrap_or_default(), older.len() as u64);

        let shown_in_chats = |row: &&MessageSummary| {
            matches!(
                role(row.folder),
                Some(FolderRole::Inbox | FolderRole::Archive)
            )
        };
        let mut talk = rows.iter().filter(shown_in_chats).collect::<Vec<_>>();
        talk.sort_by_key(|row| row.id);
        let chats = store.chats(None, 10).expect("chats");
        assert_eq!(
            chats.first().map(|chat| &chat.preview),
            talk.last().map(|row| &row.preview)
        );
        let unread = talk.iter().filter(|row| !row.state.seen).count();
        assert_eq!(
            chats.iter().map(|chat| chat.unread as usize).sum::<usize>(),
            unread
        );
    }
}

#[test]
fn totals_match_a_recount_after_any_change() {
    let mailbox = Mailbox::new();
    let ledger = Ledger {
        folders: ROLES.map(|role| mailbox.folder(role)).to_vec(),
        mailbox: &mailbox,
    };
    let store = &mailbox.store;
    let mut dice = Dice(7);
    for step in 0..600_u32 {
        let folder = ledger.folders[dice.roll(ROLES.len())];
        let rows = ledger.rows();
        let row = (!rows.is_empty()).then(|| rows[dice.roll(rows.len())].clone());
        match (dice.roll(8), row) {
            (0..=2, _) | (_, None) => {
                // Few names, so that copies are frequent.
                let name = dice.roll(40);
                let message = mail(&name.to_string(), name as i64, &format!("Text {step}"));
                mailbox.receive(folder, step + 1, &message);
            }
            (3, Some(row)) => store.set_seen(row.id, !row.state.seen).expect("a flag"),
            (4, Some(row)) => store.move_message(row.id, folder).expect("a move"),
            (5, Some(row)) => mailbox.place(row.id, Place::ALL[dice.roll(6)]),
            (6, Some(row)) => mailbox.lose(row.folder, row.state.uid.as_slice()),
            (_, Some(_)) => {
                // The server renames what a folder is for, and back.
                let changed = ROLES[dice.roll(ROLES.len())];
                let name = FolderRole::Archive.as_str();
                for role in [changed, FolderRole::Archive] {
                    store
                        .save_folder(&mailbox.account, name, name, role)
                        .expect("a folder");
                }
            }
        }
        ledger.check();
    }
    assert_eq!(store.mend_places().ok(), Some(0));
    ledger.check();

    store.remove_account(&mailbox.account).expect("a removal");
    assert!(store.folders(None).expect("folders").is_empty());
    let counts = store.place_counts(None).expect("counts");
    assert!(counts.iter().all(|count| count.total == 0));
}

#[test]
fn coverage_compares_a_folder_with_its_server() {
    let mailbox = Mailbox::new();
    let store = &mailbox.store;
    let inbox = mailbox.folder(FolderRole::Inbox);
    let oldest = mail("old", 90, "Text");
    mailbox.receive(inbox, 1, &oldest);
    mailbox.receive(inbox, 2, &mail("new", 5, "Text"));
    let remote = RemoteCounts {
        total: 5,
        unseen: 2,
        uid_next: 9,
        modseq: 40,
        compared_at: None,
    };
    store.save_remote_counts(inbox, &remote).expect("a change");
    store
        .reconcile_flags(inbox, &[1], &HashMap::from([(1, (true, false))]))
        .expect("a comparison");

    let coverage = store.coverage(&mailbox.account).expect("coverage");

    assert_eq!(coverage[0].remote, remote);
    assert_eq!((coverage[0].local, coverage[0].without_text), (2, 0));
    assert_eq!(
        coverage[0].oldest.map(|date| date.timestamp()),
        Some(oldest.sent_at.timestamp())
    );
}
