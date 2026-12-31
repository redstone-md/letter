use letter_updates::{Answer, Offer, SourceError, UpdateError, Updates};

use crate::{
    server::Reply,
    world::{RUNNING, Release, World},
};

async fn offer(letter: &Updates) -> Offer {
    match letter.ask_now().await.expect("an answer") {
        Answer::Newer(offer) => *offer,
        Answer::UpToDate => panic!("no offer"),
    }
}

#[tokio::test]
async fn brings_the_file_and_forgets_it_after_the_installation() {
    let world = World::new().await;
    let release = Release::new("1.10.0");
    world.publish(std::slice::from_ref(&release));
    let letter = world.letter(RUNNING);
    let offer = offer(&letter).await;
    assert_eq!(letter.ready().await.expect("no error"), None);

    let mut progress = Vec::new();
    let file = letter
        .fetch(&offer, |received| progress.push(received))
        .await
        .expect("the file");
    assert_eq!(
        std::fs::read(&file.path).expect("content"),
        release.content()
    );
    assert!(progress.is_sorted());
    assert_eq!(progress.last(), Some(&offer.size()));

    // It is still there after a restart and is not downloaded twice.
    let letter = world.letter(RUNNING);
    letter.tidy().await.expect("order");
    let ready = letter.ready().await.expect("no error");
    assert_eq!(ready.as_ref(), Some(&file));
    let requests = world.server.requests().len();
    letter.fetch(&offer, |_| ()).await.expect("the same file");
    assert_eq!(world.server.requests().len(), requests);

    let installed = world.letter(release.version);
    assert_eq!(installed.ready().await.expect("no error"), None);
    installed.tidy().await.expect("order");
    assert_eq!(world.files(), Vec::<String>::new());
}

#[tokio::test]
async fn a_file_that_was_changed_or_cut_is_never_handed_over() {
    let world = World::new().await;
    let release = Release::new("1.10.0");
    world.publish(std::slice::from_ref(&release));
    let letter = world.letter(RUNNING);
    let offer = offer(&letter).await;

    let mut other = release.content();
    other[70_000] ^= 1;
    let short = release.content()[..70_000].to_vec();
    for reply in [Reply::Content(other), Reply::Endless] {
        world.server.put(&release.path(&release.file()), reply);
        let error = letter.fetch(&offer, |_| ()).await.expect_err("a change");
        assert!(matches!(error, UpdateError::Changed { .. }), "{error:?}");
        assert_eq!(world.files(), Vec::<String>::new());
    }
    world
        .server
        .put(&release.path(&release.file()), Reply::Content(short));
    let error = letter.fetch(&offer, |_| ()).await.expect_err("a piece");
    let is_cut = matches!(
        error,
        UpdateError::Incomplete {
            received: 70_000,
            expected: 120_000
        }
    );
    assert!(is_cut, "{error:?}");
    assert_eq!(letter.ready().await.expect("no error"), None);
    assert_eq!(world.files(), Vec::<String>::new());
}

#[tokio::test]
async fn a_file_that_was_changed_on_the_disk_is_not_ready() {
    let world = World::new().await;
    world.publish(&[Release::new("1.10.0")]);
    let letter = world.letter(RUNNING);
    let file = letter
        .fetch(&offer(&letter).await, |_| ())
        .await
        .expect("the file");
    let mut content = std::fs::read(&file.path).expect("content");
    content[5] ^= 1;
    std::fs::write(&file.path, content).expect("written");
    assert_eq!(letter.ready().await.expect("no error"), None);
}

#[tokio::test]
async fn an_offer_that_was_overtaken_is_not_fetched() {
    let world = World::new().await;
    world.publish(&[Release::new("1.10.0")]);
    let letter = world.letter(RUNNING);
    let first = offer(&letter).await;
    world.publish(&[Release::new("1.11.0")]);
    offer(&letter).await;
    let error = letter.fetch(&first, |_| ()).await.expect_err("too old");
    assert!(matches!(error, UpdateError::Older { .. }), "{error:?}");
}

#[tokio::test]
async fn follows_the_server_to_its_store_and_nowhere_else() {
    let world = World::new().await;
    let release = Release::new("1.10.0");
    world.publish(std::slice::from_ref(&release));
    let letter = world.letter(RUNNING);
    let offer = offer(&letter).await;

    let file = release.path(&release.file());
    let to = |url: &str| Reply::Redirect(url.to_owned());
    for elsewhere in [
        "http://github.com/letter.zip",
        "https://192.0.2.1/letter.zip",
    ] {
        world.server.put(&file, to(elsewhere));
        let error = letter.fetch(&offer, |_| ()).await.expect_err(elsewhere);
        let is_refused = matches!(&error, UpdateError::Source(SourceError::Broken(reason))
            if reason.contains("not one of GitHub"));
        assert!(is_refused, "{error:?}");
    }

    world.server.put(&file, to(&file));
    let error = letter.fetch(&offer, |_| ()).await.expect_err("a circle");
    assert!(error.to_string().contains("too often"), "{error}");

    world
        .server
        .put("/store", Reply::Content(release.content()));
    world.server.put(&file, to("/store"));
    letter.fetch(&offer, |_| ()).await.expect("the file");
}
