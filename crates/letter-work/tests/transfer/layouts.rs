//! Files of earlier and of later programs.

use letter_attention::{CaseState, Ledger};
use letter_mail::DraftStore;
use letter_settings::Settings;
use letter_work::TransferError;
use rusqlite::Connection;

use crate::{
    computer::{ALL, Computer},
    hostile::Forged,
    mail::hour,
};

const LAYOUTS: [&str; 5] = [
    include_str!("../../migrations/001_first.sql"),
    include_str!("../../migrations/002_signals.sql"),
    include_str!("../../migrations/003_drafts.sql"),
    include_str!("../../migrations/004_jobs_and_quiet.sql"),
    include_str!("../../migrations/005_writing_and_people.sql"),
];

const ROWS: &str = "
    INSERT INTO cases(id, party, who, title, account, has_countdown, answer_way, reasons, state,
            state_since, opened_at)
        VALUES(3, 'o:host.example', 'Host Nord', 'Invoice', 'ops@example.com', 0, 'unknown', '[]',
            'needs_me', 1793606400000, 1793606400000);
    INSERT INTO case_messages
        VALUES('id:00000000000000000000000000000001|ops@example.com', 3, 1793606400000, 1);
    INSERT INTO decisions(at, by, act, target) VALUES(1793606400000, 'you', 'done', '{\"case\":3}');";

fn file_of(layout: usize) -> Forged {
    let mut forged = Forged::new();
    std::fs::remove_file(&forged.work).expect("replaced");
    let work = Connection::open(&forged.work).expect("a file");
    work.pragma_update(None, "foreign_keys", false)
        .expect("set");
    for change in &LAYOUTS[..layout] {
        work.execute_batch(change).expect("a layout");
    }
    work.execute_batch(ROWS).expect("rows");
    if (3..5).contains(&layout) {
        let draft =
            r#"{"to":"ann@example.net","body":"Dear","files":["C:\\Users\\Ann\\offer.pdf"]}"#;
        work.execute("INSERT INTO drafts VALUES(1, 5, ?1)", [draft])
            .expect("a draft");
    }
    work.pragma_update(None, "user_version", layout as i64)
        .expect("a version");
    forged.layout = layout as i64;
    forged
}

#[test]
fn a_file_of_every_earlier_layout_can_be_imported() {
    for layout in 1..=LAYOUTS.len() {
        let there = Computer::new();
        file_of(layout).write(&there.file());
        let here = Computer::new();

        let preview = here.preview(&there);
        here.import(&there, ALL);

        let open = here.work.cases(CaseState::NeedsMe, hour(0)).expect("read");
        assert_eq!(open.len(), 1, "layout {layout}");
        let has_draft = (3..5).contains(&layout);
        let lost: &[&str] = if has_draft { &["offer.pdf"] } else { &[] };
        assert_eq!(preview.lost_files, lost);
        let drafts = here.work.drafts().expect("read");
        assert_eq!(drafts.len(), usize::from(has_draft));
    }
}

#[test]
fn an_older_program_refuses_a_newer_file_and_names_the_version() {
    let (here, there) = (Computer::new(), Computer::new());
    let newer_layout = |file: &mut Forged| file.layout += 1;
    let newer_format = |file: &mut Forged| file.format += 1;
    let newer_words = |file: &mut Forged| file.settings = "mode = \"thoughts\"".into();
    let changes: [fn(&mut Forged); 3] = [newer_layout, newer_format, newer_words];
    for change in changes {
        let mut file = Forged::new();
        file.written_by = "7.1.0".into();
        change(&mut file);
        file.write(&there.file());
        let refused = here.open(&there).err();
        let Some(TransferError::NewerProgram { needed }) = refused else {
            panic!("{refused:?}");
        };
        assert_eq!(needed, "7.1.0");
    }
    // Data of a newer program is not exported by an older one either: it would
    // leave out what it does not know.
    let path = there.paths.work_database();
    let work = Connection::open(&path).expect("the file");
    work.pragma_update(None, "user_version", 99)
        .expect("a version");
    let old = Computer::at(there.home);
    let refused = old
        .transfer()
        .export(&Settings::default(), &old.file(), hour(1));
    assert!(matches!(refused, Err(TransferError::NewerProgram { .. })));
}
