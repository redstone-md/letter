//! A mail that lost its letters, beside mail that has them.

use gpui::TestAppContext;
use letter_mail::{FolderRole, MessageId, MessageState, MimeParser, ReadStage};

use super::Restorations;
use crate::{
    session::{Page, Session},
    workspace::tests::{open, wait_for},
};

const WHOLE: &str = "Vaše objednávka je připravena, zboží můžeme doručit ve čtvrtek.";
const CAME: &str = "Dobrý den, va?e objednávka je p?ipravena a zbo?í m??eme doru?it.";
const FILLED: &str = "Dobrý den, vaše objednávka je připravena a zboží můžeme doručit.";

fn receive(session: &Session, uid: u32, body: &str) -> MessageId {
    let store = &session.services.store;
    let account = session.accounts.first().expect("an account").id.clone();
    let inbox = store
        .save_folder(&account, "INBOX", "INBOX", FolderRole::Inbox)
        .expect("the inbox");
    let raw = format!(
        "From: Shop <shop{uid}@shop.example>\r\nTo: {account}\r\nSubject: Zpráva\r\n\
         Message-ID: <{uid}@shop.example>\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{body}\r\n",
        account = account.as_str()
    );
    let mail = MimeParser
        .parse(raw.as_bytes(), None, ReadStage::Complete)
        .expect("a mail");
    let state = MessageState {
        uid: Some(uid),
        ..MessageState::default()
    };
    let id = store.insert_message(&account, inbox, &mail, state);
    id.expect("a stored mail").expect("a new mail")
}

#[gpui::test]
fn words_of_own_mail_fill_the_gaps_and_the_mail_stays_as_it_came(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    let id = session.update(cx, |session, cx| {
        receive(session, 90_001, WHOLE);
        receive(session, 90_002, &format!("{WHOLE} Děkujeme."));
        let id = receive(session, 90_003, CAME);
        session.go_to(Page::Mail, cx);
        session.open_message(id, cx);
        id
    });
    let shown = |session: &Session| {
        let body = session.selected_message()?.body.clone();
        let mended = session.area::<Restorations>()?.mended(id, &body)?;
        Some(mended.text.trim().to_owned())
    };
    wait_for(&session, cx, |session| shown(session).is_some());

    session.update(cx, |session, cx| {
        assert_eq!(shown(session).as_deref(), Some(FILLED));
        // Answers, search and rules read these.
        let stored = session.services.store.message(id).expect("the mail");
        assert_eq!(stored.body.trim(), CAME);
        session.toggle_filled_in(id, cx);
        assert_eq!(shown(session), None, "what came is back");
    });
}
