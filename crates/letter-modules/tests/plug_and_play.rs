//! Drops the example module into a running host and uses it.

use std::{collections::BTreeSet, fs, path::Path, sync::mpsc, time::Duration};

use chrono::Utc;
use letter_accounts::AccountId;
use letter_core::{Arrival, MessageKey, Place};
use letter_mail::{Address, FolderId, Message, MessageId, MessageState};
use letter_modules::{ModuleError, ModuleHost, ModuleWatcher};

fn message(body: &str) -> Message {
    Message {
        id: MessageId(1),
        key: MessageKey::gmail(AccountId::from_address("me@example.com"), 1),
        account: AccountId::from_address("me@example.com"),
        folder: FolderId(1),
        rfc_id: "a".into(),
        references: Vec::new(),
        thread_key: "a".into(),
        chat_key: "ann@example.com".into(),
        from: Address::new("Ann", "ann@example.com"),
        recipients: Vec::new(),
        subject: "Hi".into(),
        body: body.into(),
        sent_at: Utc::now(),
        state: MessageState::default(),
        arrival: Arrival::default(),
        place: Place::default(),
        outgoing: false,
        has_html: false,
        attachments: Vec::new(),
    }
}

fn install_example(modules: &Path) {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/modules/word-count");
    let target = modules.join("word-count");
    fs::create_dir_all(&target).expect("a module directory");
    for file in ["server.py", "module.toml"] {
        fs::copy(example.join(file), target.join(file)).expect("a copied file");
    }
}

#[tokio::test]
async fn a_dropped_in_module_works_without_a_restart_once_enabled() {
    let directory = tempfile::tempdir().unwrap();
    let host = ModuleHost::new(directory.path(), Vec::new(), BTreeSet::new());
    let (changed, changes) = mpsc::channel();
    let _watcher = ModuleWatcher::start(directory.path(), move || {
        changed.send(()).ok();
    })
    .unwrap();
    assert!(host.manifests().is_empty());

    install_example(directory.path());
    changes.recv_timeout(Duration::from_secs(5)).unwrap();
    host.rescan();

    let refused = host.run("word-count", "count", &message("one two")).await;
    assert!(matches!(refused, Err(ModuleError::NotEnabled(_))));

    host.set_enabled("word-count", true);
    let answer = host
        .run("word-count", "count", &message("one two three"))
        .await;
    assert_eq!(answer.unwrap(), "3 words, about 1 min");
}
