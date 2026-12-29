//! What a program that is connected to `letter mcp` can read, and what is
//! noted about it.

mod world;

use letter_core::{ContentMark, MailKind};
use letter_mail::{MessageId, ReadStage};
use letter_modules::ProgramAccess;
use serde_json::json;
use world::*;

const LISTS: [&str; 2] = ["recent_mail", "search_mail"];

#[tokio::test]
async fn without_a_ticked_account_nothing_is_returned() {
    let world = World::new(ProgramAccess {
        security_mail: true,
        ..ProgramAccess::default()
    });
    let id = world.mail(ME, "lunch", vec![kind(MailKind::Person)]);
    let program = world.connect("Desk").await;
    for list in LISTS {
        assert!(program.subjects(list).await.is_empty());
    }
    let refusal = program.read(id).await.unwrap_err();
    assert!(!refusal.contains("lunch"));
}

#[tokio::test]
async fn a_program_reads_the_ticked_accounts_until_the_tick_goes() {
    let world = World::new(access(&[ME]));
    let mine = world.mail(ME, "lunch", vec![kind(MailKind::Person)]);
    let other = world.mail(WORK, "salary", vec![kind(MailKind::Money)]);
    let program = world.connect("Desk").await;
    for list in LISTS {
        assert_eq!(program.subjects(list).await, ["lunch"]);
    }
    let answer = program.read(mine).await.unwrap();
    assert_eq!(answer["account"], ME);
    assert!(answer["body"].as_str().unwrap().contains("words of lunch"));

    // A guessed id says nothing about what exists.
    let held_back = program.read(other).await.unwrap_err();
    let missing = program.read(MessageId(1)).await.unwrap_err();
    assert_eq!(held_back, missing);

    world.choice.set(access(&[WORK]));
    for list in LISTS {
        assert_eq!(program.subjects(list).await, ["salary"]);
    }
    assert!(program.read(mine).await.is_err());
}

#[tokio::test]
async fn codes_and_security_mail_are_left_out_unless_ticked() {
    let world = World::new(access(&[ME]));
    world.mail(ME, "lunch", vec![kind(MailKind::Person)]);
    let held_back = [
        world.mail(ME, "sign-in", vec![kind(MailKind::Security)]),
        world.mail(
            ME,
            "number",
            vec![kind(MailKind::Unknown), mark(ContentMark::Code)],
        ),
        world.mail(
            ME,
            "reset",
            vec![kind(MailKind::Infrastructure), mark(ContentMark::SignIn)],
        ),
        // Read by rules that did not look for codes yet.
        world.mail(ME, "old", Vec::new()),
        world.add(ME, &letter("new", "words"), ReadStage::Complete),
    ];
    let program = world.connect("Desk").await;
    for list in LISTS {
        assert_eq!(program.subjects(list).await, ["lunch"]);
    }
    for id in held_back {
        assert!(program.read(id).await.is_err());
    }

    world.choice.set(ProgramAccess {
        security_mail: true,
        ..access(&[ME])
    });
    for list in LISTS {
        assert_eq!(program.subjects(list).await.len(), 6);
    }
    for id in held_back {
        assert!(program.read(id).await.is_ok());
    }
}

#[tokio::test]
async fn a_text_that_arrives_later_is_held_back_until_it_was_analysed() {
    let world = World::new(access(&[ME]));
    let id = world.add(ME, &letter("hello", ""), ReadStage::Headers);
    world.analysed(id, vec![kind(MailKind::Unknown)]);
    let program = world.connect("Desk").await;
    assert_eq!(program.subjects("recent_mail").await, ["hello"]);
    let full = letter("hello", "words: your sign-in code is 482913");
    world
        .store
        .fill_message(id, &full, ReadStage::Complete)
        .unwrap();
    assert!(program.read(id).await.is_err());
    assert!(program.subjects("search_mail").await.is_empty());

    world.analysed(id, vec![kind(MailKind::Unknown), mark(ContentMark::Code)]);
    assert!(program.read(id).await.is_err());
}

#[tokio::test]
async fn mail_that_is_held_back_does_not_push_other_mail_out() {
    let world = World::new(access(&[ME]));
    world.mail(ME, "lunch", vec![kind(MailKind::Person)]);
    for number in 0..210 {
        let subject = format!("sign-in {number}");
        world.mail(ME, &subject, vec![kind(MailKind::Security)]);
    }
    let program = world.connect("Desk").await;
    for list in LISTS {
        assert_eq!(program.subjects(list).await, ["lunch"]);
    }
}

#[tokio::test]
async fn every_answer_is_noted_before_it_goes_out() {
    let world = World::new(access(&[ME, WORK]));
    let id = world.mail(ME, "lunch", vec![kind(MailKind::Person)]);
    let code = world.mail(WORK, "number", vec![mark(ContentMark::Code)]);
    let program = world.connect("\u{202e}Desk\n helper\u{200b}").await;
    for list in LISTS {
        program.subjects(list).await;
    }
    program.read(id).await.unwrap();
    program.read(code).await.unwrap_err();
    let name = || "Desk helper".to_owned();
    assert_eq!(
        world.noted(),
        [
            (name(), 1, 0, vec![ME.to_owned()]),
            (name(), 1, 0, vec![ME.to_owned()]),
            (name(), 0, 1, vec![ME.to_owned()]),
        ]
    );

    *world.notes.is_broken.lock().unwrap() = true;
    for (tool, arguments) in [
        ("recent_mail", json!({})),
        ("search_mail", json!({ "query": "lunch" })),
        ("read_message", json!({ "id": id.0 })),
    ] {
        let refusal = program.call(tool, arguments).await.unwrap_err();
        assert!(!refusal.contains("lunch"));
    }
}

#[tokio::test]
async fn long_texts_come_in_parts_and_long_searches_are_refused() {
    let world = World::new(access(&[ME]));
    let line = format!("{}\r\n", "ж".repeat(70));
    let text = format!("{}the end", line.repeat(1000));
    let id = world.add(ME, &letter("long", &text), ReadStage::Complete);
    world.analysed(id, vec![kind(MailKind::Person)]);
    let program = world.connect("Desk").await;

    let first = program.read(id).await.unwrap();
    assert!(!first["body"].as_str().unwrap().contains("the end"));
    let next = json!({ "id": id.0, "start": first["next_start"] });
    let last = program.call("read_message", next).await.unwrap();
    assert!(last["body"].as_str().unwrap().contains("the end"));
    assert!(last["next_start"].is_null());
    let whole = [&first, &last].map(|part| part["body"].as_str().unwrap());
    assert_eq!(whole.concat(), world.store.message(id).unwrap().body);

    let query = "word ".repeat(300);
    let refusal = program.call("search_mail", json!({ "query": query })).await;
    assert!(refusal.is_err());
}
