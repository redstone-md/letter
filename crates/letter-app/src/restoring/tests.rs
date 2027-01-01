//! A mail that lost its letters, beside mail that has them.

use std::{thread::sleep, time::Duration};

use gpui::{TestAppContext, px, size};
use letter_mail::{FolderRole, MessageId, MessageState, MimeParser, ReadStage};

use super::{Restorations, lacks_in_bubble};
use crate::{
    session::{Page, Session},
    workspace::tests::{open, settle_board, wait_for},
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

/// The words are found later than the text is shown. Seen with German words,
/// which need a second line sooner.
#[gpui::test]
fn the_text_stands_still_while_its_words_are_looked_for(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    let widths = (560..1300).step_by(80);
    let mails: Vec<_> = session.update(cx, |session, cx| {
        receive(session, 90_001, WHOLE);
        receive(session, 90_002, &format!("{WHOLE} Děkujeme."));
        let mails = (91_000..).zip(widths);
        let mails = mails.map(|(uid, width)| (receive(session, uid, CAME), width));
        let mails = mails.collect();
        session.go_to(Page::Mail, cx);
        mails
    });
    // A mail that is judged while it is open gets its card then.
    settle_board(&session, cx);
    for (id, width) in mails {
        cx.simulate_resize(size(px(width as f32), px(900.)));
        cx.run_until_parked();
        session.update(cx, |session, cx| session.open_message(id, cx));
        let text: &'static str = format!("text {}", id.0).leak();
        let mut places = Vec::new();
        for _ in 0..20 {
            while cx.executor().tick() {
                places.extend(cx.debug_bounds(text));
            }
            sleep(Duration::from_millis(5));
        }
        let is_filled = session.read_with(cx, |session, _| {
            let all = session.area::<Restorations>();
            all.and_then(|all| all.damage(id))
                .is_some_and(|it| it.count > 0)
        });
        assert!(is_filled, "no words at {width}");
        places.dedup();
        assert_eq!(places.len(), 1, "the text moved at {width}: {places:?}");
    }
}

#[gpui::test]
fn a_bubble_has_its_line_before_anybody_looked_at_the_mail(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    session.update(cx, |session, _| {
        let lacks = |uid, text| {
            let id = receive(session, uid, text);
            let mail = session.services.store.message(id).expect("the mail");
            lacks_in_bubble(&mail, session.area::<Restorations>())
        };
        assert!(lacks(90_001, CAME));
        assert!(!lacks(90_002, WHOLE));
    });
}
