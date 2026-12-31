use letter_updates::{Answer, Installation, Start, Updates, Version};

use crate::world::{RUNNING, Release, World};

const NEWER: &str = "1.10.0";

/// A Letter that came with the setup and has the file of a newer version.
async fn with_file(world: &mut World) -> Updates {
    world.installation = Installation::Setup;
    world.publish(&[Release {
        installation: Installation::Setup,
        ..Release::new(NEWER)
    }]);
    let letter = world.letter(RUNNING);
    letter.note_start().expect("noted");
    let Answer::Newer(offer) = letter.ask_now().await.expect("an answer") else {
        panic!("no offer");
    };
    letter.fetch(&offer, |_| ()).await.expect("the file");
    letter
}

#[tokio::test]
async fn the_first_start_of_a_new_version_tells_what_is_new_once() {
    let mut world = World::new().await;
    let old = with_file(&mut world).await;
    old.hold().await.expect("no error").expect("the file");

    let new = world.letter(NEWER);
    let Start::Arrived(arrived) = new.note_start().expect("noted") else {
        panic!("a new version");
    };
    assert_eq!(arrived.version, Version::new(1, 10, 0));
    assert_eq!(arrived.notes, "### Added\n\n- What is new in 1.10.0.");
    assert_eq!(new.note_start().expect("noted"), Start::Usual);
    // Who puts an old program in place again hears nothing of it.
    let old = world.letter(RUNNING).note_start().expect("noted");
    assert_eq!(old, Start::Usual);
}

#[tokio::test]
async fn the_old_version_tells_once_that_the_new_one_never_came() {
    let mut world = World::new().await;
    let letter = with_file(&mut world).await;
    letter.put_off(&Version::new(1, 10, 0)).expect("noted");
    letter.hold().await.expect("no error").expect("the file");

    let letter = world.letter(RUNNING);
    let told = letter.note_start().expect("noted");
    assert_eq!(told, Start::NotPlaced(Version::new(1, 10, 0)));
    let known = letter.known();
    assert!(known.offer.is_some() && known.quiet_until.is_none());
    assert_eq!(letter.note_start().expect("noted"), Start::Usual);

    // This time the window has told it already.
    letter.hold().await.expect("no error").expect("the file");
    letter.give_up_placing().expect("noted");
    let told = world.letter(RUNNING).note_start().expect("noted");
    assert_eq!(told, Start::Usual);
}

/// Whoever wants to exchange the checked file has to wait until the setup has
/// ended.
#[cfg(windows)]
#[tokio::test]
async fn nobody_exchanges_the_file_while_it_is_held() {
    let mut world = World::new().await;
    let letter = with_file(&mut world).await;
    let path = letter.ready().await.expect("no error").expect("it").path;
    let held = letter.hold().await.expect("no error").expect("the file");
    std::fs::write(&path, "another").expect_err("written");
    std::fs::rename(&path, path.with_extension("old")).expect_err("renamed");
    std::fs::remove_file(&path).expect_err("deleted");
    std::fs::read(&path).expect("the system has to read it");
    drop(held);
    std::fs::write(&path, "another").expect("nobody holds it");
    assert!(letter.hold().await.expect("no error").is_none());
}
