//! From the quiet offer to the words, with the mail of the demo.

use gpui::{Entity, TestAppContext, VisualTestContext};
use letter_mail::MessageId;
use letter_translate::Paragraph;

use super::{
    Translations,
    download::COUNTING,
    state::{Choice, MailTranslation, Phase},
};
use crate::{
    session::{Page, Session},
    workspace::tests::{open, settle},
};

const SENDER: &str = "m.dvorakova@galerie-most.example";

fn is_so(
    session: &Entity<Session>,
    cx: &mut VisualTestContext,
    is_there: impl Fn(&Session) -> bool,
) -> bool {
    (0..100).any(|_| {
        settle(session, cx);
        cx.executor().advance_clock(COUNTING);
        cx.run_until_parked();
        session.read_with(cx, |session, _| is_there(session))
    })
}

fn state(session: &Session, id: MessageId) -> Option<&MailTranslation> {
    session.area::<Translations>()?.mails.get(&id)
}

#[gpui::test]
fn a_czech_mail_is_offered_downloaded_for_and_read_in_english(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    let id = session.update(cx, |session, cx| {
        let store = &session.services.store;
        let chats = store.chats(None, 100).expect("the chats");
        let chat = chats.iter().find(|chat| chat.key == SENDER);
        let chat = chat.expect("the gallery");
        let mails = store.chat(&chat.account, &chat.key).expect("its mail");
        let id = mails.iter().rfind(|mail| !mail.outgoing).expect("one").id;
        session.go_to(Page::Mail, cx);
        session.open_message(id, cx);
        id
    });
    let offered = |session: &Session| {
        let mail = session.selected_message()?;
        session.offered_language(mail).map(str::to_owned)
    };
    assert!(is_so(&session, cx, |it| offered(it).is_some()));
    assert_eq!(
        session.read_with(cx, |it, _| offered(it)).as_deref(),
        Some("cs")
    );

    // Nothing is downloaded before the user has read how much it is.
    session.update(cx, Session::translate_current);
    assert!(is_so(&session, cx, |it| state(it, id).is_some_and(
        |mail| matches!(mail.phase, Phase::Missing(bytes) if bytes > 0)
    )));
    // A wrong guess is put right before anything is downloaded, and stays so.
    session.update(cx, |session, cx| {
        for language in ["de", "cs"] {
            session.choose_translation((id, Choice::From), language, cx);
            assert_eq!(offered(session).as_deref(), Some(language));
            let from = state(session, id).and_then(|mail| mail.from.clone());
            assert_eq!(from.as_deref(), Some(language));
        }
    });
    session.update(cx, |session, cx| session.download_languages(id, cx));
    let sentence = Paragraph {
        text: "můžete mi prosím poslat podepsanou nabídku? Potřebuji ji pro účetní.".into(),
        links: Vec::new(),
    };
    let words = |session: &Session| {
        let words = session.area::<Translations>()?.words(id, &sentence)?;
        Some(words.text.clone())
    };
    assert!(is_so(&session, cx, |it| words(it).is_some()));
    let shown = session.read_with(cx, |it, _| words(it));
    assert!(shown.is_some_and(|words| words.starts_with("Can you please send me")));

    session.update(cx, |session, cx| {
        session.translate_current(cx);
        assert_eq!(words(session), None, "the original is back");
        session.never_offer_translation("cs", cx);
        assert_eq!(offered(session), None);
    });
}
