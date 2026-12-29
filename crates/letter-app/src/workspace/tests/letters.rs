//! Letters that are written with the keys of the window alone.

use letter_attention::{CaseChange, CaseId, CaseState, CaseUpdate, Ledger as _};
use letter_mail::{Address, Draft, DraftStore as _, FolderRole, MailScope};

use super::*;
use crate::{
    app::{
        dispatch::{DispatchEvent, FollowUp, SentLetter},
        presence::Wish,
    },
    session::writing::{Letter, LetterFile, Sending, Slot},
};
use gpui::Modifiers;

fn press(keys: &str, session: &Entity<Session>, cx: &mut VisualTestContext) {
    sleep(BURST + BURST / 4);
    cx.simulate_keystrokes(keys);
    settle(session, cx);
}

/// The cursor stays in the field of the answer, so that field must not swallow
/// the key that takes the letter back.
#[gpui::test]
fn a_sent_answer_comes_back_with_the_same_hand(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle(&session, cx);
    session.update(cx, |session, cx| {
        session.go_to(Page::Mail, cx);
        let id = session.mail.rows.id_at(1).expect("a mail");
        session.open_message(id, cx);
    });
    settle(&session, cx);
    press("r", &session, cx);
    cx.simulate_input("Tuesday suits me");
    settle(&session, cx);
    let waiting = |session: &Session| session.services.dispatch.unsent().expect("the outbox");
    let main = cx.update(|_, cx| Modifiers::secondary_key(cx));
    cx.simulate_modifiers_change(main);
    press("secondary-enter", &session, cx);
    cx.simulate_modifiers_change(Modifiers::none());
    session.read_with(cx, |session, _| assert_eq!(waiting(session).len(), 1));

    press("secondary-z", &session, cx);
    session.read_with(cx, |session, _| {
        assert!(waiting(session).is_empty());
        let drafts = session.services.work.drafts().expect("the drafts");
        assert!(drafts.iter().any(|it| it.preview == "Tuesday suits me"));
    });
}

/// Sends an answer to an open case whose end was chosen before.
fn answer(case: CaseId, wish: &FollowUp, session: &Entity<Session>, cx: &mut VisualTestContext) {
    session.update(cx, |session, cx| {
        let letter = Letter {
            account: session.accounts[0].id.clone(),
            answers: None,
            draft: Draft {
                to: Address::parse_list("ann@example.org"),
                subject: format!("Case {}", case.0),
                body: "Friday suits me.".into(),
                ..Draft::default()
            },
            files: Vec::new(),
            follow_up: Some(wish.written()),
        };
        session.post(letter, Slot::default(), Sending::NewMail, cx, |_, _| {});
    });
    settle(session, cx);
}

/// What the couriers tell once the last letter is out.
fn is_out(session: &Entity<Session>, cx: &mut VisualTestContext) -> SentLetter {
    let sent = session.update(cx, |session, cx| {
        let unsent = session.services.dispatch.unsent().expect("the outbox");
        let letter = unsent.last().expect("a letter").clone();
        let sent = SentLetter {
            id: letter.id,
            subject: letter.content.mail.subject,
            key: None,
            is_copy_due: false,
            is_new: false,
            is_open: false,
            account: letter.content.account,
            follow_up: letter.content.follow_up,
        };
        let (unsent, out) = (Vec::new(), vec![sent.clone()]);
        session.hear_dispatch(DispatchEvent::Posted { unsent, sent: out }, cx);
        sent
    });
    settle(session, cx);
    sent
}

#[gpui::test]
fn an_answer_closes_its_case_only_while_nothing_new_joined_it(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle(&session, cx);
    let (first, second) = session.read_with(cx, |session, _| {
        let cases = &session.attention.board.needs_me;
        (cases[0].id, cases[1].id)
    });
    let state = |case: CaseId, session: &Session| {
        let case = session.services.work.case(case).expect("the cases");
        case.expect("the case").state
    };
    answer(first, &FollowUp::Close(first, None), &session, cx);
    is_out(&session, cx);
    session.read_with(cx, |session, _| {
        assert_eq!(state(first, session), CaseState::Done)
    });

    answer(second, &FollowUp::Close(second, None), &session, cx);
    session.update(cx, |session, _| {
        let services = &session.services;
        let scope = MailScope::Role {
            account: None,
            role: FolderRole::Inbox,
        };
        let rows = services.store.list(&scope, 500).expect("the inbox");
        let is_free = |key| services.work.case_of(key).expect("the cases").is_none();
        let news = rows.iter().find(|row| is_free(&row.key)).expect("a mail");
        let change = CaseChange::Update {
            case: second,
            update: Box::new(CaseUpdate::default()),
        };
        let joined = services.work.apply(&news.key, news.sent_at, &change);
        assert_eq!(joined.expect("joined"), Some(second));
    });
    cx.executor().advance_clock(Duration::from_secs(60));
    let sent = is_out(&session, cx);
    session.update(cx, |session, cx| {
        assert_eq!(state(second, session), CaseState::NeedsMe);
        // "Sent" was said first.
        session.dismiss_notice(cx);
        let words = rust_i18n::t!("outbox.case_has_news", subject = sent.subject);
        let shown = session.notice.as_ref().map(|notice| notice.text.as_str());
        assert_eq!(shown, Some(words.as_ref()), "the user learns why");
    });
}

/// The disk was full, the editor was closed, and then the window: nothing said
/// that the letter ended with it.
#[gpui::test]
fn the_window_stays_while_a_letter_would_be_lost(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle(&session, cx);
    let folder = tempfile::tempdir().expect("a folder");
    let file = folder.path().join("offer.pdf");
    let (wishes, mut wished) = futures::channel::mpsc::unbounded();
    session.update(cx, |session, cx| {
        session.presence.wishes = Some(wishes);
        session.settings.notifications.keep_watching = Some(false);
        assert!(session.may_close(cx), "nothing is written yet");
        let letter = Letter {
            account: session.accounts[0].id.clone(),
            answers: None,
            draft: Draft {
                subject: "The offer".into(),
                body: "It is attached.".into(),
                ..Draft::default()
            },
            // It cannot be read, so the letter cannot be saved.
            files: vec![LetterFile::OnDisk(file.clone())],
            follow_up: None,
        };
        session.leave_letter(Slot::default(), letter, None, cx);
    });
    settle(&session, cx);
    let may_end = |cx: &mut VisualTestContext| {
        let saving = session.update(cx, |session, cx| session.save_before_end(cx));
        settle(&session, cx);
        cx.foreground_executor().block_test(saving)
    };
    session.update(cx, |session, cx| assert!(!session.may_close(cx)));
    assert!(matches!(wished.try_recv(), Ok(Wish::Quit)));
    assert!(!may_end(cx));
    session.read_with(cx, |session, _| {
        let asked: Vec<_> = session.writing.ending.subjects().collect();
        assert_eq!(asked, ["The offer"]);
    });

    std::fs::write(&file, "an offer").expect("a file");
    assert!(may_end(cx), "it is saved now");
}
