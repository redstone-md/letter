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

#[cfg(test)]
mod tests {
    use letter_attention::{
        OneTimeCode, Party, Proof, Relation, SenderFacts, Standing, confirming_link, one_time_code,
    };
    use letter_core::{Alternative, AlternativeKind, Link, MessageContent};
    use letter_language::Language;

    use super::*;

    /// Whatever language somebody tries Letter in, both buttons are there.
    #[test]
    fn both_mails_offer_their_button_in_every_language() {
        let sender = SenderFacts {
            party: Party::Person(FERRIES.1.into()),
            name: FERRIES.0.into(),
            address: FERRIES.1.into(),
            standing: Standing::Proven,
            proof: Proof::None,
            relation: Relation::New,
            is_forwarded_by_me: false,
            answers_go_elsewhere: false,
        };
        let mut missing = Vec::new();
        for tag in Language::offered().into_iter().map(Language::tag) {
            let subject = t!("demo.sign_in.subject", locale = tag);
            let body = t!("demo.sign_in.body", locale = tag);
            let code = one_time_code(&format!("{subject}\n{body}"));
            let code = code.map(|code| (OneTimeCode::copied(&code), code.life()));
            if code != Some(("482913".to_owned(), TimeDelta::minutes(20))) {
                missing.push(format!("{tag}: {code:?}"));
            }

            let mut part = Alternative::whole(
                AlternativeKind::Html,
                t!("demo.confirm.body", locale = tag).into_owned(),
            );
            part.links.push(Link {
                target: LINK.to_owned(),
                label: t!("demo.confirm.button", locale = tag).into_owned(),
            });
            let mail = MessageContent {
                subject: t!("demo.confirm.subject", locale = tag).into_owned(),
                alternatives: vec![part],
                ..MessageContent::default()
            };
            if confirming_link(&mail, &sender).is_none() {
                missing.push(format!("{tag}: {}", mail.alternatives[0].links[0].label));
            }
        }
        assert!(missing.is_empty(), "{missing:#?}");
    }
}
