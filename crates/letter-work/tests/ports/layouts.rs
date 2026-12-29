//! A file of every earlier layout opens and can do what this program does.

use letter_mail::{OutboxLog, SearchQuery, UnsubscribeLog};
use letter_work::WorkStore;
use rusqlite::Connection;

use crate::old_files::{LAYOUTS, file_of};

#[test]
fn every_earlier_file_opens_and_keeps_its_rows() {
    for layout in 1..=LAYOUTS.len() {
        let folder = tempfile::tempdir().expect("a folder");
        let file = folder.path().join("work.db");
        let old = file_of(&file, layout);
        old.execute_batch(
            "INSERT INTO traffic(account, day, bytes) VALUES('me@firm.example', '2026-05-04', 7)",
        )
        .expect("a row");
        drop(old);

        let store = WorkStore::open(&file, &folder.path().join("copies")).expect("opens");

        store
            .add_view("Bills", &SearchQuery::default())
            .expect("a view");
        assert_eq!(store.views().expect("the views").len(), 1);
        assert!(store.unsent().expect("the outbox").is_empty());
        assert!(store.wishes().expect("newsletters").is_empty());
        drop(store);
        let now = Connection::open(&file).expect("the file");
        let bytes: i64 = now
            .query_row("SELECT bytes FROM traffic", [], |row| row.get(0))
            .expect("the row");
        assert_eq!(bytes, 7, "layout {layout}");
        let version: i64 = now
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .expect("a version");
        assert_eq!(
            version,
            LAYOUTS.len() as i64,
            "a layout is missing in the list"
        );
    }
}
