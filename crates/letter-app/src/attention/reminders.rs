//! A short reminder in the language of the conversation, from a fixed template.

use gpui::{AppContext as _, Context, Entity};
use letter_attention::{Heard, Language, ReturnItem, WordRules};
use letter_core::MessageContent;
use letter_language::Language as Spoken;
use letter_mail::{MailStore, MessageId};
use rust_i18n::t;

use crate::session::Session;

/// Opens an answer to a question that nobody answered, with a reminder in it.
/// The user reads and sends it.
pub fn remind(session: &Entity<Session>, item: ReturnItem, cx: &mut gpui::App) {
    session.update(cx, |session, cx| prepare(session, item, cx));
}

fn prepare(session: &mut Session, item: ReturnItem, cx: &mut Context<Session>) {
    let Some(id) = session.message_of(&item) else {
        return session.inform(t!("bar.not_here"), cx);
    };
    session.open_message(id, cx);
    let here = Spoken::current();
    let store = session.services.store.clone();
    let reading = cx.background_spawn(async move { language(&store, id, here) });
    cx.spawn(async move |this, cx| {
        let text = t!("reminder.text", locale = reading.await.tag()).into_owned();
        this.update(cx, |session, cx| session.prepare_answer(id, text, cx))
            .ok();
    })
    .detach();
}

/// Blocks on the store. English is understood where the language of the mail is
/// unknown.
fn language(store: &MailStore, id: MessageId, here: Spoken) -> Spoken {
    let content = store.content(id).inspect_err(|error| {
        tracing::warn!(%error, "the language of a mail cannot be read");
    });
    content.map_or(Spoken::ENGLISH, |content| {
        let heard = WordRules::new().hear(&content);
        answer_language(&heard, &content, here)
    })
}

/// Serbs, Croats and Bosnians read each other's reminders, and their mail is
/// hard to tell apart.
const SIBLINGS: [Language; 3] = [Language::Serbian, Language::Croatian, Language::Bosnian];

/// In which language to answer a mail, for somebody who works in `here`.
fn answer_language(heard: &Heard, content: &MessageContent, here: Spoken) -> Spoken {
    let own = here.tag().split('-').next().and_then(Language::from_code);
    let only = match heard.likely.as_slice() {
        [only] if !heard.is_foreign => Some(*only),
        _ => None,
    };
    let sure = heard.language.or(heard.nearly).or(only);
    let own = own.filter(|own| match sure {
        Some(sure) => SIBLINGS.contains(own) && SIBLINGS.contains(&sure),
        None => !heard.is_foreign && heard.likely.contains(own),
    });
    let Some(language) = own.or(sure) else {
        return Spoken::ENGLISH;
    };
    let tag = match language {
        sibling if SIBLINGS.contains(&sibling) && is_cyrillic(content) => "sr",
        Language::Serbian => "sr-Latn",
        other => other.code(),
    };
    Spoken::from_tag(tag).unwrap_or(Spoken::ENGLISH)
}

fn is_cyrillic(content: &MessageContent) -> bool {
    let texts = content.alternatives.iter().map(|it| it.text.as_str());
    let mut signs = texts.chain([content.subject.as_str()]).flat_map(str::chars);
    let first = signs.find(|sign| sign.is_alphabetic() && !sign.is_ascii());
    first.is_some_and(|sign| ('\u{400}'..='\u{4ff}').contains(&sign))
}

#[cfg(test)]
mod tests {
    use letter_core::{Alternative, AlternativeKind};

    use super::*;

    fn answered(text: &str, here: Spoken) -> &'static str {
        let content = MessageContent {
            alternatives: vec![Alternative {
                kind: AlternativeKind::Plain,
                text: text.to_owned(),
                sections: Vec::new(),
                links: Vec::new(),
                pictures: Vec::new(),
                is_complete: true,
            }],
            ..MessageContent::default()
        };
        answer_language(&WordRules::new().hear(&content), &content, here).tag()
    }

    #[test]
    fn a_reminder_exists_in_every_language_that_is_read() {
        let english = t!("reminder.text", locale = "en");
        for language in Language::ALL {
            let spoken = Spoken::from_tag(language.code()).expect("a language of the interface");
            let text = t!("reminder.text", locale = spoken.tag());
            assert_eq!(
                text == english,
                language == Language::English,
                "{language:?}"
            );
        }
        assert!(t!("reminder.text", locale = "sr-Latn").starts_with("Poštovani"));
    }

    #[test]
    fn a_reminder_follows_the_language_of_the_mail() {
        let german = "Sehr geehrte Frau Berger,\n\nkönnten Sie mir bitte bis Freitag die \
                      unterschriebenen Unterlagen für die Wohnung schicken?";
        assert_eq!(answered(german, Spoken::RUSSIAN), "de");
        let greek = "Καλημέρα,\n\nμπορείτε να μου στείλετε το υπογεγραμμένο συμβόλαιο μέχρι την \
                     Παρασκευή;";
        assert_eq!(answered(greek, Spoken::RUSSIAN), "el");
        assert_eq!(answered("5512", Spoken::RUSSIAN), "en");
    }

    #[test]
    fn a_reminder_in_serbian_keeps_the_letters_of_the_mail() {
        let cyrillic = "Поштовани,\n\nда ли бисте могли да ми пошаљете потписан уговор до петка? \
                        Унапред хвала и срдачан поздрав.";
        assert_eq!(answered(cyrillic, Spoken::ENGLISH), "sr");
        let latin = "Poštovani,\n\nda li biste mogli da mi pošaljete potpisan ugovor do petka? \
                     Unapred hvala i srdačan pozdrav.";
        let serbian = Spoken::from_tag("sr").expect("Serbian");
        assert_eq!(answered(latin, serbian), "sr-Latn");
    }
}
