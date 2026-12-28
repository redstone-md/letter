use letter_mail::{KeptDraft, StoredDraft};

use crate::support::{hour, store};

#[test]
fn a_draft_is_kept_in_its_last_version_until_it_is_sent() {
    let store = store();
    let written = |id, hours, body: &str| StoredDraft {
        id,
        changed_at: hour(hours),
        draft: KeptDraft {
            to: "ops@example.com".into(),
            body: body.into(),
            files: vec!["/tmp/report.pdf".into()],
            ..KeptDraft::default()
        },
    };
    store.save_draft(&written(1, 0, "Dear")).expect("saved");
    store.save_draft(&written(2, 1, "Hello")).expect("saved");
    let last = written(1, 2, "Dear customer");
    store.save_draft(&last).expect("saved");

    let drafts = store.drafts().expect("drafts");
    assert_eq!(drafts, [last, written(2, 1, "Hello")]);

    store.remove_draft(1).expect("removed");
    assert_eq!(store.drafts().expect("drafts").len(), 1);
}
