//! A file of every earlier layout opens and can do what this program does.

use letter_mail::SearchQuery;
use letter_work::WorkStore;
use rusqlite::Connection;

const LAYOUTS: [&str; 7] = [
    include_str!("../../migrations/001_first.sql"),
    include_str!("../../migrations/002_signals.sql"),
    include_str!("../../migrations/003_drafts.sql"),
    include_str!("../../migrations/004_jobs_and_quiet.sql"),
    include_str!("../../migrations/005_writing_and_people.sql"),
    include_str!("../../migrations/006_figures.sql"),
    include_str!("../../migrations/007_planned_and_unsubscribed.sql"),
];

#[test]
fn every_earlier_file_gets_the_views_and_keeps_its_rows() {
    for layout in 1..=LAYOUTS.len() {
        let folder = tempfile::tempdir().expect("a folder");
        let file = folder.path().join("work.db");
        let old = Connection::open(&file).expect("a file");
        for change in &LAYOUTS[..layout] {
            old.execute_batch(change).expect("a layout");
        }
        old.execute_batch(
            "INSERT INTO traffic(account, day, bytes) VALUES('me@firm.example', '2026-05-04', 7)",
        )
        .expect("a row");
        old.pragma_update(None, "user_version", layout as i64)
            .expect("a version");
        drop(old);

        let store = WorkStore::open(&file, &folder.path().join("copies")).expect("opens");

        store
            .add_view("Bills", &SearchQuery::default())
            .expect("a view");
        assert_eq!(store.views().expect("the views").len(), 1);
        drop(store);
        let now = Connection::open(&file).expect("the file");
        let bytes: i64 = now
            .query_row("SELECT bytes FROM traffic", [], |row| row.get(0))
            .expect("the row");
        assert_eq!(bytes, 7, "layout {layout}");
    }
}
