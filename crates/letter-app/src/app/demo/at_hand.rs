//! Two mails that somebody waits for: a code to sign in, and a link that
//! confirms an address.

use chrono::{DateTime, TimeDelta, Utc};
use letter_mail::{Address, FolderRole, HtmlBody};
use rust_i18n::t;

use super::{
    Mail,
    post::Envelope,
    world::{PERSONAL, Person},
};

const LIBRARY: Person = ("City Library", "signin@library.example");
const FERRIES: Person = ("Ferry Club", "hello@ferry-club.example");
const LINK: &str = "https://ferry-club.example/confirm/7f3a";

pub(super) fn mails(now: DateTime<Utc>) -> impl Iterator<Item = Mail> {
    let code = t!("demo.sign_in.body").into_owned();
    let words = t!("demo.confirm.body");
    let label = t!("demo.confirm.button");
    let design = HtmlBody {
        markup: format!("<p>{words}</p><p><a href=\"{LINK}\">{label}</a></p>"),
        images: Vec::new(),
    };
    let text = format!("{words}\n\n{LINK}");
    let write = move |name, minutes, person: Person, body: &dyn Fn(&Envelope) -> Vec<u8>| {
        let at = now - TimeDelta::minutes(minutes);
        let subject = t!(format!("demo.{name}.subject"));
        let raw = body(&Envelope {
            name,
            from: Address::new(person.0, person.1),
            to: PERSONAL,
            subject: &subject,
            at,
            answers: None,
            is_proven: Some(true),
            is_newsletter: false,
        });
        Mail {
            name: name.to_owned(),
            account: PERSONAL,
            role: FolderRole::Inbox,
            at,
            seen: false,
            raw,
        }
    };
    [
        write("sign_in", 1, LIBRARY, &|it| it.plain(&code)),
        write("confirm", 4, FERRIES, &|it| it.designed(&text, &design)),
    ]
    .into_iter()
}
