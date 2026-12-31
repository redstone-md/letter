use chrono::TimeDelta;
use letter_updates::{Answer, Installation, SourceError, UpdateError, Updates};

use crate::{
    server::Reply,
    world::{LISTING, RUNNING, Release, World},
};

/// The offered version, or what was said instead.
async fn answer(letter: &Updates) -> String {
    match letter.ask_now().await {
        Ok(Answer::UpToDate) => "nothing".to_owned(),
        Ok(Answer::Newer(offer)) => offer.version().to_string(),
        Err(error) => error.to_string(),
    }
}

#[tokio::test]
async fn asks_once_a_day_unless_the_user_switched_it_off() {
    let world = World::new().await;
    world.publish(&[Release::new("1.10.0")]);
    let letter = world.letter(RUNNING);
    assert_eq!(letter.ask_daily(false).await.expect("no question"), None);
    assert_eq!(world.questions(), 0);

    let answer = letter.ask_daily(true).await.expect("an answer");
    assert!(matches!(answer, Some(Answer::Newer(_))));
    // The release was just published, but nothing is missing.
    world.wait(TimeDelta::hours(23));
    // Another start is no reason to ask again.
    let letter = world.letter(RUNNING);
    assert_eq!(letter.ask_daily(true).await.expect("a rest"), None);
    assert_eq!(world.questions(), 1);
    let known = letter.known();
    let version = known.offer.expect("the earlier answer").version().clone();
    assert_eq!(version.to_string(), "1.10.0");
    assert!(known.answered.is_some());

    // The server says "unchanged", and the checksums are known already.
    let requests = world.asked().len();
    world.wait(TimeDelta::hours(1));
    let answer = letter.ask_daily(true).await.expect("an answer");
    assert!(matches!(answer, Some(Answer::Newer(_))));
    assert_eq!(world.asked().len(), requests + 1);
    let last = world.server.requests().pop().expect("a request");
    assert!(last.contains("if-none-match"), "{last}");

    // A clock that was wrong for a while does not silence Letter.
    world.wait(TimeDelta::days(-30));
    assert_eq!(
        letter.next_question().expect("a moment"),
        letter_updates::Clock::now(world.clock.as_ref())
    );
}

#[tokio::test]
async fn a_question_tells_nothing_about_the_user() {
    let world = World::new().await;
    world.publish(&[Release::new("1.10.0")]);
    world.letter(RUNNING).ask_now().await.expect("an answer");
    assert_eq!(
        world.server.requests(),
        [
            "/repos/owner/letter/releases?per_page=20 accept: application/vnd.github+json, \
             user-agent: Letter, x-github-api-version: 2022-11-28",
            "/owner/letter/releases/download/v1.10.0/SHA256SUMS accept: */*, user-agent: Letter",
        ]
    );
}

/// The list as GitHub gave it on 30 December 2026, with one prerelease.
#[tokio::test]
async fn reads_the_real_list_of_github() {
    // Only for the Mac it has a file for each processor that runs the tests.
    let mut world = World::new().await;
    world.installation = Installation::MacApp;
    let list = include_bytes!("releases.json").to_vec();
    world.server.put(LISTING, Reply::Content(list));
    let sums = include_bytes!("releases.sha256").to_vec();
    let path = "/owner/letter/releases/download/v0.0.1/SHA256SUMS";
    world.server.put(path, Reply::Content(sums));
    assert_eq!(answer(&world.letter("0.0.1")).await, "nothing");
    assert_eq!(answer(&world.letter("0.0.0")).await, "0.0.1");
}

#[tokio::test]
async fn takes_the_highest_version_whose_files_are_there() {
    let world = World::new().await;
    let letter = world.letter(RUNNING);
    let draft = Release {
        is_draft: true,
        ..Release::new("3.0.0")
    };
    let half = Release {
        is_uploaded: false,
        ..Release::new("2.1.0")
    };
    let without_sums = Release {
        has_sums: false,
        ..Release::new("2.0.0")
    };
    world.publish(&[
        Release::new("1.9.0"),
        draft.clone(),
        half.clone(),
        Release::new("1.10.0-beta.1"),
        without_sums,
        Release::new("1.10.0"),
    ]);
    assert_eq!(answer(&letter).await, "1.10.0");
    // The release that is being filled is looked for again soon.
    world.wait(TimeDelta::hours(2));
    world.publish(&[draft, Release::new("2.1.0")]);
    let answer = letter.ask_daily(true).await.expect("an answer");
    let Some(Answer::Newer(offer)) = answer else {
        panic!("no offer");
    };
    assert_eq!(offer.version().to_string(), "2.1.0");
    assert_eq!(offer.notes(), "### Added\n\n- What is new in 2.1.0.");
}

#[tokio::test]
async fn an_unfinished_release_is_named_but_not_offered() {
    let world = World::new().await;
    world.publish(&[Release {
        is_uploaded: false,
        ..Release::new("1.10.0")
    }]);
    let letter = world.letter(RUNNING);
    let error = letter.ask_now().await.expect_err("no file");
    assert!(matches!(error, UpdateError::NoFile { .. }), "{error:?}");
    assert_eq!(letter.known().offer, None);
}

#[tokio::test]
async fn an_older_or_equal_version_is_no_news() {
    let world = World::new().await;
    world.publish(&[Release::new("1.10.0")]);
    for running in ["1.10.0", "1.11.0", "2.0.0-beta.1"] {
        assert_eq!(answer(&world.letter(running)).await, "nothing", "{running}");
    }
}

#[tokio::test]
async fn does_not_go_back_to_a_version_below_one_that_was_offered() {
    let world = World::new().await;
    let letter = world.letter(RUNNING);
    world.publish(&[Release::new("1.10.0"), Release::new("1.9.0")]);
    assert_eq!(answer(&letter).await, "1.10.0");
    world.publish(&[Release::new("1.9.0")]);
    let error = letter.ask_now().await.expect_err("a way back");
    assert!(matches!(error, UpdateError::Older { .. }), "{error:?}");
    assert_eq!(letter.known().offer, None);
}

#[tokio::test]
async fn list_and_checksums_have_to_agree() {
    let world = World::new().await;
    world.publish(&[Release {
        digest: Some("0".repeat(64)),
        ..Release::new("1.10.0")
    }]);
    let letter = world.letter(RUNNING);
    let error = letter.ask_now().await.expect_err("two answers");
    assert!(matches!(error, UpdateError::Changed { .. }), "{error:?}");
    assert_eq!(letter.known().offer, None);

    // Files that were replaced for the same version are read anew.
    world.publish(&[Release::new("1.10.0")]);
    assert_eq!(answer(&letter).await, "1.10.0");
}

#[tokio::test]
async fn without_an_answer_it_tries_again_after_an_hour() {
    let world = World::new().await;
    // Nobody listens on the port for "nothing".
    let letter = world.letter_with("http://127.0.0.1:9/owner/letter", RUNNING, None);
    let error = letter.ask_daily(true).await.expect_err("no network");
    assert!(
        matches!(error, UpdateError::Source(SourceError::Unreachable(_))),
        "{error:?}"
    );
    assert_eq!(letter.ask_daily(true).await.expect("a rest"), None);
    world.wait(TimeDelta::hours(1));

    // Everybody behind one address shares the questions of an hour.
    let reset = letter_updates::Clock::now(world.clock.as_ref()) + TimeDelta::minutes(90);
    let refusal = Reply::Refusal(403, "x-ratelimit-reset", reset.timestamp().to_string());
    world.server.put(LISTING, refusal);
    let letter = world.letter(RUNNING);
    let error = letter
        .ask_daily(true)
        .await
        .expect_err("too many questions");
    assert!(
        matches!(error, UpdateError::Source(SourceError::Busy { .. })),
        "{error:?}"
    );
    assert_eq!(letter.next_question().expect("a moment"), reset);
    world.wait(TimeDelta::minutes(90));

    // A server that answers with an error was asked, so the day counts.
    world
        .server
        .put(LISTING, Reply::Refusal(500, "x-none", String::new()));
    let error = letter.ask_daily(true).await.expect_err("no list");
    assert!(matches!(
        error,
        UpdateError::Source(SourceError::Status(500))
    ));
    world.wait(TimeDelta::hours(23));
    assert_eq!(letter.ask_daily(true).await.expect("a rest"), None);
}

#[tokio::test]
async fn nonsense_and_an_endless_list_are_refused() {
    let world = World::new().await;
    let letter = world.letter(RUNNING);
    world.server.put(LISTING, Reply::Endless);
    let error = letter.ask_now().await.expect_err("too much");
    let is_cut = matches!(error, UpdateError::Source(SourceError::TooLarge { .. }));
    assert!(is_cut, "{error:?}");
    world.server.put(
        LISTING,
        Reply::Content(b"<html>Sign in to the hotel".to_vec()),
    );
    let error = letter.ask_now().await.expect_err("no list");
    let is_named = matches!(error, UpdateError::Source(SourceError::Unreadable(_)));
    assert!(is_named, "{error:?}");
}
