use chrono::TimeDelta;
use letter_updates::{
    Answer, DESCRIPTION_FILE, InvalidAddress, SourceError, UpdateAddress, UpdateError,
};

use crate::{
    server::Reply,
    world::{RUNNING, Release, World, new_keys},
};

#[tokio::test]
async fn asks_once_a_day_and_only_with_consent() {
    let world = World::new().await;
    world.publish(&Release::default());
    let asked = |world: &World| world.server.requests().len() / 2;

    for consent in [None, Some(false)] {
        let answer = world.letter(RUNNING).ask_daily(consent).await;
        assert_eq!(answer.expect("no question"), None);
    }
    assert_eq!(asked(&world), 0);

    let letter = world.letter(RUNNING);
    let answer = letter.ask_daily(Some(true)).await.expect("an answer");
    assert!(matches!(answer, Some(Answer::Newer(_))));
    world.wait(TimeDelta::hours(23));
    // Another start is no reason to ask again.
    let letter = world.letter(RUNNING);
    assert_eq!(letter.ask_daily(Some(true)).await.expect("a rest"), None);
    assert_eq!(asked(&world), 1);
    let version = letter
        .known()
        .expect("the earlier answer")
        .version()
        .clone();
    assert_eq!(version.to_string(), "1.10.0");

    world.wait(TimeDelta::hours(1));
    let answer = letter.ask_daily(Some(true)).await.expect("an answer");
    assert!(answer.is_some());
    assert_eq!(asked(&world), 2);

    // A clock that was wrong for a while does not silence Letter.
    world.wait(TimeDelta::days(-30));
    assert_eq!(
        letter.next_question().expect("a moment"),
        letter_updates::Clock::now(world.clock.as_ref())
    );
}

#[tokio::test]
async fn a_request_tells_nothing_but_the_name_of_a_file() {
    let world = World::new().await;
    world.publish(&Release::default());
    world.letter(RUNNING).ask_now().await.expect("an answer");
    let told = "accept: */*, user-agent: Letter";
    assert_eq!(
        world.server.requests(),
        [
            format!("/releases/letter-update.json {told}"),
            format!("/releases/letter-update.json.minisig {told}"),
        ]
    );
}

#[tokio::test]
async fn without_a_network_it_tries_again_after_an_hour() {
    let world = World::new().await;
    // Nobody listens on the port for "nothing".
    let letter = world.letter_asking("http://127.0.0.1:9/", RUNNING);
    let error = letter.ask_daily(Some(true)).await.expect_err("no network");
    assert!(
        matches!(error, UpdateError::Source(SourceError::Unreachable(_))),
        "{error:?}"
    );
    assert_eq!(letter.ask_daily(Some(true)).await.expect("a rest"), None);
    world.wait(TimeDelta::hours(1));

    // A server that answers with an error was asked, so the day counts.
    let letter = world.letter(RUNNING);
    let error = letter.ask_daily(Some(true)).await.expect_err("no release");
    assert!(matches!(
        error,
        UpdateError::Source(SourceError::Status(404))
    ));
    world.wait(TimeDelta::hours(23));
    assert_eq!(letter.ask_daily(Some(true)).await.expect("a rest"), None);
}

#[tokio::test]
async fn an_older_or_equal_version_is_no_news() {
    let world = World::new().await;
    world.publish(&Release::default());
    for running in ["1.10.0", "1.11.0", "2.0.0-beta.1"] {
        let answer = world.letter(running).ask_now().await.expect("an answer");
        assert_eq!(answer, Answer::UpToDate, "{running}");
    }
}

#[tokio::test]
async fn refuses_what_the_owner_did_not_sign() {
    let world = World::new().await;
    world.publish_text(&world.describe(&Release::default()), &new_keys());
    let error = world.letter(RUNNING).ask_now().await.expect_err("a forger");
    assert!(matches!(error, UpdateError::NotSigned), "{error:?}");

    world.publish(&Release::default());
    let changed = world
        .describe(&Release::default())
        .replace("Finds", "Loses");
    world
        .server
        .put(DESCRIPTION_FILE, Reply::Content(changed.into_bytes()));
    let error = world.letter(RUNNING).ask_now().await.expect_err("a change");
    assert!(matches!(error, UpdateError::NotSigned), "{error:?}");
    assert_eq!(world.letter(RUNNING).known(), None);
}

#[tokio::test]
async fn refuses_a_description_out_of_its_time() {
    let world = World::new().await;
    let release = Release {
        published: 2,
        ..Release::default()
    };
    world.publish(&release);
    let error = world.letter(RUNNING).ask_now().await.expect_err("too soon");
    assert!(
        matches!(error, UpdateError::FromTheFuture { .. }),
        "{error:?}"
    );

    world.publish(&Release::default());
    let letter = world.letter(RUNNING);
    letter.ask_now().await.expect("an answer");
    world.wait(TimeDelta::days(60));
    let error = letter.ask_now().await.expect_err("too late");
    assert!(matches!(error, UpdateError::Expired { .. }), "{error:?}");
    assert_eq!(letter.known(), None);
}

#[tokio::test]
async fn does_not_go_back() {
    let world = World::new().await;
    let old = Release {
        version: "1.9.0",
        ..Release::default()
    };
    let earlier = world.describe(&Release::default());
    world.wait(TimeDelta::hours(1));
    world.publish(&Release::default());
    let letter = world.letter(RUNNING);
    letter.ask_now().await.expect("an answer");

    // An older version, and the same version as it was described before.
    for text in [world.describe(&old), earlier] {
        world.publish_text(&text, &world.keys);
        let error = letter.ask_now().await.expect_err("a way back");
        assert!(matches!(error, UpdateError::Older { .. }), "{error:?}");
        let known = letter.known().expect("the newer one");
        assert_eq!(known.version().to_string(), "1.10.0");
    }
}

#[tokio::test]
async fn names_a_version_that_has_no_file_for_this_computer() {
    let world = World::new().await;
    world.publish(&Release {
        system: "windows",
        ..Release::default()
    });
    let error = world.letter(RUNNING).ask_now().await.expect_err("no file");
    assert_eq!(
        error.to_string(),
        "version 1.10.0 has no file for linux-x86_64"
    );
}

#[tokio::test]
async fn refuses_signed_mistakes_without_harm() {
    let world = World::new().await;
    let text = world.describe(&Release::default());
    let file = Release::default().file();
    let mistakes = [
        ("\"format\": 1", "\"format\": 2"),
        ("\"product\": \"letter\"", "\"product\": \"other\""),
        (file.as_str(), "../../letter-1.10.0-linux-x86_64.zip"),
        (file.as_str(), "letter-1.10.0-linux-x86_64.zip?a=b"),
        ("\"size\": 120000", "\"size\": 9000000000000"),
        ("\"linux\"", "\"windows\""),
    ];
    for (right, wrong) in mistakes {
        assert!(text.contains(right), "{right}");
        world.publish_text(&text.replace(right, wrong), &world.keys);
        let error = world.letter(RUNNING).ask_now().await.expect_err(wrong);
        let is_named = matches!(
            error,
            UpdateError::UnknownFormat(2) | UpdateError::Unreadable(_)
        );
        assert!(is_named, "{error:?}");
    }

    // A later Letter may add fields, and an editor on Windows other line ends,
    // which must reach the disk and come back unchanged.
    let more = text
        .replace("\"format\": 1", "\"format\": 1, \"channel\": \"calm\"")
        .replace('\n', "\r\n");
    world.publish_text(&more, &world.keys);
    let letter = world.letter(RUNNING);
    let answer = letter.ask_now().await.expect("an answer");
    assert!(matches!(answer, Answer::Newer(_)));
    assert!(letter.known().is_some());
}

#[tokio::test]
async fn an_endless_description_is_cut_off() {
    let world = World::new().await;
    world.server.put(DESCRIPTION_FILE, Reply::Endless);
    let error = world.letter(RUNNING).ask_now().await.expect_err("too much");
    assert!(matches!(error, UpdateError::TooLarge { .. }), "{error:?}");
}

#[test]
fn an_address_is_encrypted_and_holds_no_secret() {
    let address: UpdateAddress = "https://example.com/letter".parse().expect("an address");
    assert_eq!(address.to_string(), "https://example.com/letter/");
    assert_eq!(address.host(), "example.com");
    let refusals = [
        ("http://example.com/letter/", InvalidAddress::NotEncrypted),
        (
            "file:///tmp/",
            InvalidAddress::NotAnAddress("file:///tmp/".into()),
        ),
        ("https://me:word@example.com/", InvalidAddress::TooMuch),
        ("https://example.com/?user=me", InvalidAddress::TooMuch),
    ];
    for (text, refusal) in refusals {
        assert_eq!(text.parse::<UpdateAddress>(), Err(refusal));
    }
}
