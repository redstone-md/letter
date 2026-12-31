//! One-time codes in all languages of the interface: each has a mail with one,
//! and a mail about an order whose numbers must not be offered.

use std::collections::BTreeMap;

use chrono::TimeDelta;
use letter_attention::{OneTimeCode, Packs, one_time_code};
use serde::Deserialize;

const MAILS: &str = include_str!("codes_everywhere.toml");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Mails {
    code: String,
    none: String,
}

#[test]
fn every_language_shows_its_codes_and_nothing_that_looks_like_one() {
    let mails: BTreeMap<String, Mails> = toml::from_str(MAILS).expect("the mails");
    assert_eq!(mails.len(), Packs::shared().heads().count());
    let mut wrong = Vec::new();
    for (language, mail) in &mails {
        let found = one_time_code(&mail.code);
        let found = found.map(|code| (code.copied(), code.life()));
        if found != Some(("482913".to_owned(), TimeDelta::minutes(10))) {
            wrong.push(format!("{language}: {found:?} in {:?}", mail.code));
        }
        // Two wrong codes would hide each other, so each paragraph stands alone
        // as well.
        for text in std::iter::once(mail.none.as_str()).chain(mail.none.split("\n\n")) {
            if let Some(code) = one_time_code(text).as_ref().map(OneTimeCode::copied) {
                wrong.push(format!("{language}: {code} in {text:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
