//! Every text that the program asks for by a plain key exists in English.

use std::{fs, path::Path};

use letter_language::Texts;
use rust_i18n::Backend;

/// What a key stands behind in the code. `plural` wants its forms.
const CALLS: [&str; 5] = [
    "t!(",
    "TextField::new(",
    "plural(",
    "plural_with(",
    "Line::new(",
];

fn sources(folder: &Path, found: &mut Vec<String>) {
    for entry in fs::read_dir(folder).expect("a folder of the program") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|it| it == "rs") {
            found.push(fs::read_to_string(&path).expect("a source file"));
        }
    }
}

fn keys<'a>(source: &'a str, call: &str) -> impl Iterator<Item = &'a str> {
    let calls = source.split(call).skip(1);
    let quoted = calls.filter_map(|rest| rest.trim_start().strip_prefix('"'));
    let keys = quoted.filter_map(|rest| rest.split_once('"').map(|(key, _)| key));
    let is_whole = |key: &str| !key.ends_with('.') && !key.contains(['{', ' ']);
    keys.filter(move |key| key.contains('.') && is_whole(key))
}

#[test]
fn a_key_in_the_code_has_a_text() {
    let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("../letter-app/src");
    let mut files = Vec::new();
    sources(&app, &mut files);
    let is_known = |key: &str| Texts.translate("en", key).is_some();
    let mut unknown = Vec::new();
    for source in &files {
        for call in CALLS {
            let forms = call.starts_with("plural");
            let missing = keys(source, call).filter(|key| {
                let key = if forms { &format!("{key}.one") } else { *key };
                !is_known(key)
            });
            unknown.extend(missing.map(str::to_owned));
        }
    }
    assert!(unknown.is_empty(), "no text for {unknown:?}");
}
