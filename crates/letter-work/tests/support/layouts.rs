//! Files as earlier programs wrote them.

use std::path::Path;

use rusqlite::Connection;

/// One change for each layout. The last one is the layout of today, and each new
/// one belongs here.
pub const LAYOUTS: [&str; 9] = [
    include_str!("../../migrations/001_first.sql"),
    include_str!("../../migrations/002_signals.sql"),
    include_str!("../../migrations/003_drafts.sql"),
    include_str!("../../migrations/004_jobs_and_quiet.sql"),
    include_str!("../../migrations/005_writing_and_people.sql"),
    include_str!("../../migrations/006_figures.sql"),
    include_str!("../../migrations/007_planned_and_unsubscribed.sql"),
    include_str!("../../migrations/008_views_and_space.sql"),
    include_str!("../../migrations/009_matter.sql"),
];

/// A new file with this layout, open for the rows of a test.
pub fn file_of(path: &Path, layout: usize) -> Connection {
    let file = Connection::open(path).expect("a file");
    file.pragma_update(None, "foreign_keys", false)
        .expect("set");
    for change in &LAYOUTS[..layout] {
        file.execute_batch(change).expect("a layout");
    }
    file.pragma_update(None, "user_version", layout as i64)
        .expect("a version");
    file
}
